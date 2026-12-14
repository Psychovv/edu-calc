//! Persistência em SQLite. Um arquivo local por instalação.

use std::path::Path;

use edu_core::model::{
    Assessment, AssessmentInput, Gradebook, GradebookRow, Id, Student, Subject, SubjectInput,
};
use edu_core::{evaluate, GradeEntry, GradingRules, StudentInput};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};

/// Migrações em ordem. Nunca altere uma que já foi publicada: acrescente outra.
/// A versão aplicada fica em `PRAGMA user_version`.
const MIGRATIONS: &[&str] = &[
    r#"
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE subjects (
        id            INTEGER PRIMARY KEY,
        name          TEXT NOT NULL,
        term          TEXT NOT NULL DEFAULT '',
        total_classes INTEGER NOT NULL DEFAULT 0 CHECK (total_classes >= 0)
    );
    CREATE TABLE students (
        id   INTEGER PRIMARY KEY,
        name TEXT NOT NULL
    );
    CREATE TABLE enrollments (
        subject_id  INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
        student_id  INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
        absences    INTEGER NOT NULL DEFAULT 0 CHECK (absences >= 0),
        resit_score REAL,
        PRIMARY KEY (subject_id, student_id)
    );
    CREATE TABLE assessments (
        id         INTEGER PRIMARY KEY,
        subject_id INTEGER NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
        name       TEXT NOT NULL,
        weight     REAL NOT NULL CHECK (weight > 0),
        position   INTEGER NOT NULL
    );
    CREATE TABLE grades (
        assessment_id INTEGER NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
        student_id    INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
        score         REAL NOT NULL,
        PRIMARY KEY (assessment_id, student_id)
    );
"#,
    r#"
    -- Turmas importadas dos arquivos da SED. match_key casa a mesma turma
    -- vinda de arquivos diferentes (nome/escola/ano normalizados).
    CREATE TABLE classes (
        id        INTEGER PRIMARY KEY,
        name      TEXT NOT NULL,
        school    TEXT NOT NULL DEFAULT '',
        year      TEXT NOT NULL DEFAULT '',
        match_key TEXT NOT NULL UNIQUE
    );
    ALTER TABLE subjects ADD COLUMN class_id INTEGER REFERENCES classes(id) ON DELETE CASCADE;
    ALTER TABLE students ADD COLUMN ra TEXT;
    CREATE UNIQUE INDEX students_ra ON students(ra) WHERE ra IS NOT NULL;
    -- Aulas dadas no período; exato = veio do mapão (não é sobrescrito por dedução).
    ALTER TABLE assessments ADD COLUMN classes_given INTEGER;
    ALTER TABLE assessments ADD COLUMN classes_exact INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE class_students (
        class_id          INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
        student_id        INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
        status            TEXT NOT NULL DEFAULT '',
        annual_attendance REAL,
        notes             TEXT NOT NULL DEFAULT '',
        PRIMARY KEY (class_id, student_id)
    );
    -- Faltas por período (bimestre) de cada aluno.
    CREATE TABLE period_records (
        assessment_id INTEGER NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
        student_id    INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
        absences      INTEGER NOT NULL DEFAULT 0,
        compensated   INTEGER NOT NULL DEFAULT 0,
        classes       INTEGER,
        PRIMARY KEY (assessment_id, student_id)
    );
"#,
    // 3: conselho de classe.
    r#"
    ALTER TABLE class_students ADD COLUMN number INTEGER;
    -- Bimestre do mapão de onde vieram situação, nº e frequência anual
    -- (5 = fechamento final). Um mapão mais antigo não sobrescreve um mais novo.
    ALTER TABLE class_students ADD COLUMN source_period INTEGER NOT NULL DEFAULT 0;
    -- Decisão do conselho: '' (não decidida), 'promoted' ou 'retained'.
    ALTER TABLE class_students ADD COLUMN decision TEXT NOT NULL DEFAULT '';
"#,
];

/// Apaga alunos que não estão em nenhuma disciplina nem turma.
pub(crate) const DELETE_ORPHAN_STUDENTS: &str = "DELETE FROM students
    WHERE id NOT IN (SELECT student_id FROM enrollments)
      AND id NOT IN (SELECT student_id FROM class_students)";

const RULES_KEY: &str = "grading_rules";

pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> AppResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        // journal_mode devolve o modo aplicado, por isso o `_and_check`.
        let _: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&mut self) -> AppResult<()> {
        let current: u32 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        if current as usize > MIGRATIONS.len() {
            return Err(AppError::invalid(
                "O banco de dados foi criado por uma versão mais nova do EduCalc.",
            ));
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as u32)?;
            tx.commit()?;
        }
        Ok(())
    }

    // ---- Regras ---------------------------------------------------------------

    pub fn rules(&self) -> AppResult<GradingRules> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [RULES_KEY],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match json {
            Some(j) => serde_json::from_str(&j)?,
            None => GradingRules::default(),
        })
    }

    pub fn set_rules(&self, rules: &GradingRules) -> AppResult<()> {
        rules.validate()?;
        let above: i64 = self.conn.query_row(
            "SELECT (SELECT COUNT(*) FROM grades WHERE score > ?1)
                  + (SELECT COUNT(*) FROM enrollments WHERE resit_score > ?1)",
            [rules.max_score],
            |r| r.get(0),
        )?;
        if above > 0 {
            return Err(AppError::invalid(format!(
                "Existem {above} nota(s) acima da nova nota máxima. Corrija-as antes de mudar a escala."
            )));
        }
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![RULES_KEY, serde_json::to_string(rules)?],
        )?;
        Ok(())
    }

    // ---- Disciplinas ------------------------------------------------------------

    pub fn subjects(&self) -> AppResult<Vec<Subject>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, term, total_classes, class_id FROM subjects ORDER BY term DESC, name",
        )?;
        let rows = stmt.query_map([], subject_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn subject(&self, id: Id) -> AppResult<Subject> {
        self.conn
            .query_row(
                "SELECT id, name, term, total_classes, class_id FROM subjects WHERE id = ?1",
                [id],
                subject_from_row,
            )
            .optional()?
            .ok_or(AppError::NotFound)
    }

    pub fn create_subject(&self, input: &SubjectInput) -> AppResult<Subject> {
        let name = required(&input.name, "O nome da disciplina")?;
        self.conn.execute(
            "INSERT INTO subjects (name, term, total_classes) VALUES (?1, ?2, ?3)",
            params![name, input.term.trim(), input.total_classes],
        )?;
        self.subject(self.conn.last_insert_rowid())
    }

    pub fn update_subject(&self, id: Id, input: &SubjectInput) -> AppResult<Subject> {
        let name = required(&input.name, "O nome da disciplina")?;
        let changed = self.conn.execute(
            "UPDATE subjects SET name = ?1, term = ?2, total_classes = ?3 WHERE id = ?4",
            params![name, input.term.trim(), input.total_classes, id],
        )?;
        found(changed)?;
        self.subject(id)
    }

    pub fn delete_subject(&mut self, id: Id) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        found(tx.execute("DELETE FROM subjects WHERE id = ?1", [id])?)?;
        tx.execute(DELETE_ORPHAN_STUDENTS, [])?;
        tx.commit()?;
        Ok(())
    }

    // ---- Alunos -----------------------------------------------------------------

    pub fn add_student(&mut self, subject_id: Id, name: &str) -> AppResult<Student> {
        let name = required(name, "O nome do aluno")?;
        self.subject(subject_id)?;
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO students (name) VALUES (?1)", [name])?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO enrollments (subject_id, student_id) VALUES (?1, ?2)",
            [subject_id, id],
        )?;
        tx.commit()?;
        Ok(Student {
            id,
            name: name.to_owned(),
            ra: None,
        })
    }

    pub fn rename_student(&self, id: Id, name: &str) -> AppResult<()> {
        let name = required(name, "O nome do aluno")?;
        found(self.conn.execute(
            "UPDATE students SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?)
    }

    /// Tira o aluno da disciplina (com suas notas nela). Se ele não estiver em
    /// mais nenhuma disciplina, o cadastro do aluno também é apagado.
    pub fn remove_student(&mut self, subject_id: Id, student_id: Id) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        found(tx.execute(
            "DELETE FROM enrollments WHERE subject_id = ?1 AND student_id = ?2",
            [subject_id, student_id],
        )?)?;
        tx.execute(
            "DELETE FROM grades WHERE student_id = ?1
               AND assessment_id IN (SELECT id FROM assessments WHERE subject_id = ?2)",
            [student_id, subject_id],
        )?;
        tx.execute(
            "DELETE FROM students WHERE id = ?1
               AND NOT EXISTS (SELECT 1 FROM enrollments WHERE student_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM class_students WHERE student_id = ?1)",
            [student_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    // ---- Avaliações -------------------------------------------------------------

    pub fn add_assessment(&self, subject_id: Id, input: &AssessmentInput) -> AppResult<Assessment> {
        let name = required(&input.name, "O nome da avaliação")?;
        check_weight(input.weight)?;
        self.subject(subject_id)?;
        self.conn.execute(
            "INSERT INTO assessments (subject_id, name, weight, position)
             VALUES (?1, ?2, ?3,
                     (SELECT COALESCE(MAX(position), 0) + 1 FROM assessments WHERE subject_id = ?1))",
            params![subject_id, name, input.weight],
        )?;
        Ok(Assessment {
            id: self.conn.last_insert_rowid(),
            name: name.to_owned(),
            weight: input.weight,
        })
    }

    pub fn update_assessment(&self, id: Id, input: &AssessmentInput) -> AppResult<()> {
        let name = required(&input.name, "O nome da avaliação")?;
        check_weight(input.weight)?;
        found(self.conn.execute(
            "UPDATE assessments SET name = ?1, weight = ?2 WHERE id = ?3",
            params![name, input.weight, id],
        )?)
    }

    pub fn delete_assessment(&self, id: Id) -> AppResult<()> {
        found(
            self.conn
                .execute("DELETE FROM assessments WHERE id = ?1", [id])?,
        )
    }

    // ---- Lançamentos ------------------------------------------------------------

    pub fn set_grade(
        &self,
        assessment_id: Id,
        student_id: Id,
        score: Option<f64>,
    ) -> AppResult<()> {
        match score {
            None => {
                self.conn.execute(
                    "DELETE FROM grades WHERE assessment_id = ?1 AND student_id = ?2",
                    [assessment_id, student_id],
                )?;
            }
            Some(score) => {
                self.check_score(score)?;
                // Garante que o aluno está matriculado na disciplina da avaliação.
                let enrolled: bool = self.conn.query_row(
                    "SELECT EXISTS (
                        SELECT 1 FROM assessments a
                        JOIN enrollments e ON e.subject_id = a.subject_id
                        WHERE a.id = ?1 AND e.student_id = ?2)",
                    [assessment_id, student_id],
                    |r| r.get(0),
                )?;
                if !enrolled {
                    return Err(AppError::NotFound);
                }
                self.conn.execute(
                    "INSERT INTO grades (assessment_id, student_id, score) VALUES (?1, ?2, ?3)
                     ON CONFLICT(assessment_id, student_id) DO UPDATE SET score = excluded.score",
                    params![assessment_id, student_id, score],
                )?;
            }
        }
        Ok(())
    }

    pub fn set_absences(&self, subject_id: Id, student_id: Id, absences: u32) -> AppResult<()> {
        found(self.conn.execute(
            "UPDATE enrollments SET absences = ?1 WHERE subject_id = ?2 AND student_id = ?3",
            params![absences, subject_id, student_id],
        )?)
    }

    pub fn set_resit(&self, subject_id: Id, student_id: Id, score: Option<f64>) -> AppResult<()> {
        if let Some(s) = score {
            self.check_score(s)?;
        }
        found(self.conn.execute(
            "UPDATE enrollments SET resit_score = ?1 WHERE subject_id = ?2 AND student_id = ?3",
            params![score, subject_id, student_id],
        )?)
    }

    // ---- Diário -----------------------------------------------------------------

    pub fn gradebook(&self, subject_id: Id) -> AppResult<Gradebook> {
        let subject = self.subject(subject_id)?;
        let rules = self.rules()?;

        let assessments: Vec<Assessment> = self
            .conn
            .prepare(
                "SELECT id, name, weight FROM assessments WHERE subject_id = ?1 ORDER BY position, id",
            )?
            .query_map([subject_id], |r| {
                Ok(Assessment {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    weight: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut grade_stmt = self
            .conn
            .prepare("SELECT score FROM grades WHERE assessment_id = ?1 AND student_id = ?2")?;

        let enrollments: Vec<(Student, u32, Option<f64>)> = self
            .conn
            .prepare(
                "SELECT s.id, s.name, e.absences, e.resit_score, s.ra
                 FROM enrollments e JOIN students s ON s.id = e.student_id
                 WHERE e.subject_id = ?1
                 ORDER BY s.name COLLATE NOCASE, s.id",
            )?
            .query_map([subject_id], |r| {
                Ok((
                    Student {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        ra: r.get(4)?,
                    },
                    r.get(2)?,
                    r.get(3)?,
                ))
            })?
            .collect::<Result<_, _>>()?;

        let mut rows = Vec::with_capacity(enrollments.len());
        for (student, absences, resit_score) in enrollments {
            let scores = assessments
                .iter()
                .map(|a| {
                    grade_stmt
                        .query_row([a.id, student.id], |r| r.get(0))
                        .optional()
                })
                .collect::<Result<Vec<Option<f64>>, _>>()?;
            let input = StudentInput {
                grades: assessments
                    .iter()
                    .zip(&scores)
                    .map(|(a, &score)| GradeEntry {
                        weight: a.weight,
                        score,
                    })
                    .collect(),
                absences,
                total_classes: subject.total_classes,
                resit_score,
            };
            let outcome = evaluate(&input, &rules)?;
            rows.push(GradebookRow {
                student,
                scores,
                absences,
                resit_score,
                outcome,
            });
        }

        Ok(Gradebook {
            subject,
            assessments,
            rows,
        })
    }

    fn check_score(&self, score: f64) -> AppResult<()> {
        let max = self.rules()?.max_score;
        if score.is_finite() && (0.0..=max).contains(&score) {
            Ok(())
        } else {
            Err(AppError::invalid(format!(
                "A nota deve estar entre 0 e {max}."
            )))
        }
    }
}

fn subject_from_row(r: &rusqlite::Row) -> rusqlite::Result<Subject> {
    Ok(Subject {
        id: r.get(0)?,
        name: r.get(1)?,
        term: r.get(2)?,
        total_classes: r.get(3)?,
        class_id: r.get(4)?,
    })
}

fn required<'a>(value: &'a str, field: &str) -> AppResult<&'a str> {
    let v = value.trim();
    if v.is_empty() {
        Err(AppError::invalid(format!("{field} é obrigatório.")))
    } else {
        Ok(v)
    }
}

fn check_weight(weight: f64) -> AppResult<()> {
    if weight.is_finite() && weight > 0.0 {
        Ok(())
    } else {
        Err(AppError::invalid("O peso deve ser maior que zero."))
    }
}

fn found(changed: usize) -> AppResult<()> {
    if changed == 0 {
        Err(AppError::NotFound)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use edu_core::Status;

    fn setup() -> (Db, Subject) {
        let db = Db::in_memory().unwrap();
        let subject = db
            .create_subject(&SubjectInput {
                name: " Matemática ".into(),
                term: "2026.1".into(),
                total_classes: 40,
            })
            .unwrap();
        (db, subject)
    }

    #[test]
    fn migrations_are_idempotent() {
        let mut db = Db::in_memory().unwrap();
        db.migrate().unwrap();
        let v: u32 = db
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
    }

    #[test]
    fn full_flow_produces_outcomes() {
        let (mut db, subject) = setup();
        db.set_rules(&GradingRules {
            attendance_scope: edu_core::AttendanceScope::PerSubject,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(subject.name, "Matemática");

        let p1 = db
            .add_assessment(
                subject.id,
                &AssessmentInput {
                    name: "P1".into(),
                    weight: 1.0,
                },
            )
            .unwrap();
        let p2 = db
            .add_assessment(
                subject.id,
                &AssessmentInput {
                    name: "P2".into(),
                    weight: 2.0,
                },
            )
            .unwrap();
        let ana = db.add_student(subject.id, "Ana").unwrap();
        let bia = db.add_student(subject.id, "Bia").unwrap();

        db.set_grade(p1.id, ana.id, Some(5.0)).unwrap();
        db.set_grade(p2.id, ana.id, Some(8.0)).unwrap();
        db.set_grade(p1.id, bia.id, Some(9.0)).unwrap();
        db.set_absences(subject.id, bia.id, 11).unwrap(); // 40 aulas → máx. 10

        let gb = db.gradebook(subject.id).unwrap();
        assert_eq!(gb.assessments.len(), 2);
        assert_eq!(gb.rows[0].student.name, "Ana");
        assert_eq!(gb.rows[0].scores, vec![Some(5.0), Some(8.0)]);
        assert_eq!(gb.rows[0].outcome.average, Some(7.0));
        assert_eq!(gb.rows[0].outcome.status, Status::Approved);
        assert_eq!(gb.rows[1].scores, vec![Some(9.0), None]);
        assert_eq!(gb.rows[1].outcome.status, Status::FailedByAttendance);

        // Apagar a nota volta a pendente.
        db.set_absences(subject.id, bia.id, 0).unwrap();
        db.set_grade(p1.id, bia.id, None).unwrap();
        let gb = db.gradebook(subject.id).unwrap();
        assert_eq!(gb.rows[1].outcome.status, Status::Pending);
        assert_eq!(gb.rows[1].outcome.average, None);

        // Remover o aluno apaga suas notas e o cadastro.
        db.remove_student(subject.id, ana.id).unwrap();
        let grades: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM grades", [], |r| r.get(0))
            .unwrap();
        assert_eq!(grades, 0);
        assert_eq!(db.gradebook(subject.id).unwrap().rows.len(), 1);
    }

    #[test]
    fn deleting_subject_cascades() {
        let (mut db, subject) = setup();
        let a = db
            .add_assessment(
                subject.id,
                &AssessmentInput {
                    name: "P1".into(),
                    weight: 1.0,
                },
            )
            .unwrap();
        let s = db.add_student(subject.id, "Ana").unwrap();
        db.set_grade(a.id, s.id, Some(7.0)).unwrap();
        db.delete_subject(subject.id).unwrap();
        for table in ["assessments", "grades", "enrollments", "students"] {
            let n: i64 = db
                .conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table} deveria estar vazia");
        }
    }

    #[test]
    fn validates_input() {
        let (mut db, subject) = setup();
        assert!(db.add_student(subject.id, "   ").is_err());
        assert!(db
            .add_assessment(
                subject.id,
                &AssessmentInput {
                    name: "P1".into(),
                    weight: 0.0
                }
            )
            .is_err());
        let a = db
            .add_assessment(
                subject.id,
                &AssessmentInput {
                    name: "P1".into(),
                    weight: 1.0,
                },
            )
            .unwrap();
        let s = db.add_student(subject.id, "Ana").unwrap();
        assert!(db.set_grade(a.id, s.id, Some(10.5)).is_err());
        assert!(db.set_grade(a.id, s.id, Some(-1.0)).is_err());
        assert!(matches!(
            db.set_grade(a.id, 999, Some(5.0)),
            Err(AppError::NotFound)
        ));
    }

    #[test]
    fn rules_roundtrip_and_scale_guard() {
        let (mut db, subject) = setup();
        assert_eq!(db.rules().unwrap(), GradingRules::default());

        let rules = GradingRules {
            max_score: 100.0,
            passing_average: 60.0,
            ..Default::default()
        };
        db.set_rules(&rules).unwrap();
        assert_eq!(db.rules().unwrap(), rules);

        let a = db
            .add_assessment(
                subject.id,
                &AssessmentInput {
                    name: "P1".into(),
                    weight: 1.0,
                },
            )
            .unwrap();
        let s = db.add_student(subject.id, "Ana").unwrap();
        db.set_grade(a.id, s.id, Some(80.0)).unwrap();

        // Voltar para escala 0–10 com uma nota 80 lançada deve ser recusado.
        assert!(db.set_rules(&GradingRules::default()).is_err());
    }
}
