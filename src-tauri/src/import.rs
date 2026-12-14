//! Grava no banco o que o `edu-import` leu dos arquivos da SED.
//!
//! A importação é idempotente: importar o mesmo arquivo de novo, ou um
//! boletim mais completo (com o 4º bimestre), atualiza as notas e faltas sem
//! duplicar turmas, disciplinas ou alunos. Valores em branco ("-") no
//! arquivo nunca apagam o que já está gravado.

use std::collections::HashMap;

use edu_core::model::{Id, ImportKind, ImportReport};
use edu_import::attendance::{classes_for, infer_classes};
use edu_import::boletim::{Boletim, BoletimStudent, PERIODS};
use edu_import::mapao::Mapao;
use edu_import::normalize::{key, school_key};
use rusqlite::{params, OptionalExtension, Transaction};

use crate::db::Db;
use crate::error::AppResult;

/// Abaixo desta fração de alunos coerentes, avisamos que as aulas deduzidas
/// de uma disciplina/bimestre são pouco confiáveis.
const LOW_CONFIDENCE: f64 = 0.8;

impl Db {
    /// Importa um boletim em lote. Um PDF pode trazer mais de uma turma.
    pub fn import_boletim(&mut self, boletim: &Boletim) -> AppResult<Vec<ImportReport>> {
        let max_score = self.rules()?.max_score;
        let mut groups: Vec<(String, Vec<&BoletimStudent>)> = Vec::new();
        for s in &boletim.students {
            let k = class_key(&s.class_name, &s.school, &s.year);
            match groups.iter_mut().find(|(gk, _)| *gk == k) {
                Some((_, list)) => list.push(s),
                None => groups.push((k, vec![s])),
            }
        }

        let tx = self.conn.transaction()?;
        let mut reports = Vec::new();
        for (i, (_, students)) in groups.iter().enumerate() {
            let mut report = import_boletim_class(&tx, students, max_score)?;
            if i == 0 {
                // Avisos do arquivo como um todo vão no primeiro relatório.
                report
                    .warnings
                    .splice(0..0, boletim.warnings.iter().cloned());
            }
            reports.push(report);
        }
        tx.commit()?;
        Ok(reports)
    }

    /// Importa um mapão: situação dos alunos, frequência anual oficial e as
    /// notas/faltas do bimestre do fechamento.
    pub fn import_mapao(&mut self, mapao: &Mapao) -> AppResult<ImportReport> {
        let max_score = self.rules()?.max_score;
        let tx = self.conn.transaction()?;
        let class_id = ensure_class(&tx, &mapao.class_name, &mapao.school, &mapao.year)?;
        let mut warnings = Vec::new();

        let mut subject_periods = Vec::new();
        for s in &mapao.subjects {
            let subject_id = ensure_subject(&tx, class_id, &s.name, &mapao.year)?;
            let periods = ensure_periods(&tx, subject_id)?;
            if let (Some(p), Some(classes)) = (mapao.period, s.classes_given) {
                tx.execute(
                    "UPDATE assessments SET classes_given = ?1, classes_exact = 1 WHERE id = ?2",
                    params![classes, periods[p - 1]],
                )?;
            }
            subject_periods.push((subject_id, periods));
        }

        // O mesmo aluno pode aparecer duas vezes (matrícula antiga
        // transferida + matrícula atual). Vale a linha ativa, ou a última.
        let mut chosen: HashMap<String, usize> = HashMap::new();
        let mut statuses: HashMap<String, Vec<String>> = HashMap::new();
        for (i, st) in mapao.students.iter().enumerate() {
            let k = key(&st.name);
            let label = match st.number {
                Some(n) => format!("nº {n} {}", st.status),
                None => st.status.clone(),
            };
            statuses.entry(k.clone()).or_default().push(label);
            let replace = match chosen.get(&k) {
                None => true,
                Some(&prev) => key(&mapao.students[prev].status) != "ATIVO",
            };
            if replace {
                chosen.insert(k, i);
            }
        }

        let source_period = mapao.period.map_or(5, |p| p as u32);
        let mut new_students = 0;
        let mut inactive = 0;
        let mut out_of_range = 0;
        for (i, st) in mapao.students.iter().enumerate() {
            let k = key(&st.name);
            if chosen[&k] != i {
                continue;
            }
            let (student_id, created) = ensure_student(&tx, class_id, &st.name, None)?;
            new_students += u32::from(created);
            if key(&st.status) != "ATIVO" {
                inactive += 1;
            }
            let all = &statuses[&k];
            let notes = if all.len() > 1 {
                format!(
                    "Aparece {} vezes no mapão ({}); foi usada a matrícula \"{}\".",
                    all.len(),
                    all.join(", "),
                    st.status
                )
            } else {
                String::new()
            };
            // Situação, nº e frequência anual vêm do mapão mais recente, em
            // qualquer ordem de importação.
            tx.execute(
                "UPDATE class_students SET
                        status = CASE WHEN ?6 >= source_period THEN ?1 ELSE status END,
                        annual_attendance = CASE WHEN ?6 >= source_period
                            THEN COALESCE(?2, annual_attendance) ELSE annual_attendance END,
                        number = CASE WHEN ?6 >= source_period
                            THEN COALESCE(?7, number) ELSE number END,
                        notes = CASE WHEN ?3 = '' THEN notes ELSE ?3 END,
                        source_period = MAX(source_period, ?6)
                 WHERE class_id = ?4 AND student_id = ?5",
                params![
                    st.status,
                    st.annual_attendance,
                    notes,
                    class_id,
                    student_id,
                    source_period,
                    st.number
                ],
            )?;
            let Some(p) = mapao.period else { continue };
            for ((entry, subject), (subject_id, periods)) in
                st.entries.iter().zip(&mapao.subjects).zip(&subject_periods)
            {
                if entry.grade.is_missing() && entry.absences.is_none() {
                    continue;
                }
                ensure_enrollment(&tx, *subject_id, student_id)?;
                let assessment = periods[p - 1];
                if let Some(score) = entry.grade.score() {
                    if (0.0..=max_score).contains(&score) {
                        upsert_grade(&tx, assessment, student_id, score)?;
                    } else {
                        out_of_range += 1;
                    }
                }
                if entry.absences.is_some() {
                    upsert_period(
                        &tx,
                        assessment,
                        student_id,
                        entry.absences.unwrap_or(0),
                        entry.compensated.unwrap_or(0),
                        subject.classes_given,
                    )?;
                }
            }
        }
        recompute_class(&tx, class_id)?;
        tx.commit()?;

        match mapao.period {
            Some(p) => warnings.push(format!(
                "Notas e faltas importadas no {p}º bimestre ({}).",
                mapao.closing
            )),
            None => warnings.push(format!(
                "Fechamento \"{}\": só a situação e a frequência anual foram importadas.",
                mapao.closing
            )),
        }
        if inactive > 0 {
            warnings.push(format!(
                "{inactive} aluno(s) não ativos (transferidos, remanejados...) aparecem em cinza na lista da turma."
            ));
        }
        if out_of_range > 0 {
            warnings.push(format!(
                "{out_of_range} nota(s) acima da nota máxima configurada foram ignoradas."
            ));
        }
        Ok(ImportReport {
            kind: ImportKind::Mapao,
            class_id,
            class_name: mapao.class_name.clone(),
            students: chosen.len() as u32,
            new_students,
            subjects: mapao.subjects.len() as u32,
            warnings,
        })
    }
}

fn import_boletim_class(
    tx: &Transaction,
    students: &[&BoletimStudent],
    max_score: f64,
) -> AppResult<ImportReport> {
    let first = students[0];
    let class_id = ensure_class(tx, &first.class_name, &first.school, &first.year)?;
    let mut warnings = Vec::new();

    // Disciplinas na ordem em que aparecem.
    let mut subject_names: Vec<&str> = Vec::new();
    for s in students {
        for subj in &s.subjects {
            if !subject_names.iter().any(|n| key(n) == key(&subj.name)) {
                subject_names.push(&subj.name);
            }
        }
    }

    // Aulas dadas por disciplina/bimestre, deduzidas da turma inteira.
    let mut subjects: HashMap<String, ClassSubject> = HashMap::new();
    for name in &subject_names {
        let subject_id = ensure_subject(tx, class_id, name, &first.year)?;
        let periods = ensure_periods(tx, subject_id)?;
        let mut inferred = Vec::with_capacity(PERIODS);
        for (p, &assessment) in periods.iter().enumerate() {
            let observations: Vec<(u32, u32)> = students
                .iter()
                .flat_map(|s| &s.subjects)
                .filter(|subj| key(&subj.name) == key(name))
                .filter_map(|subj| {
                    let rec = &subj.periods[p];
                    rec.attendance_pct
                        .map(|pct| (rec.absences.unwrap_or(0), pct))
                })
                .collect();
            let inference = infer_classes(&observations);
            if let Some(inf) = inference {
                tx.execute(
                    "UPDATE assessments SET classes_given = ?1 WHERE id = ?2 AND classes_exact = 0",
                    params![inf.classes, assessment],
                )?;
                if (inf.matched as f64) < LOW_CONFIDENCE * inf.total as f64 {
                    warnings.push(format!(
                        "{name}, {}º bimestre: aulas dadas deduzidas com pouca confiança \
                         ({} de {} alunos coerentes). Importe o mapão para a frequência oficial.",
                        p + 1,
                        inf.matched,
                        inf.total
                    ));
                }
            }
            // Valor efetivo (o exato do mapão tem prioridade).
            let effective: Option<u32> = tx.query_row(
                "SELECT classes_given FROM assessments WHERE id = ?1",
                [assessment],
                |r| r.get(0),
            )?;
            inferred.push(effective);
        }
        subjects.insert(
            key(name),
            ClassSubject {
                id: subject_id,
                periods,
                classes: inferred,
            },
        );
    }

    let mut new_students = 0;
    let mut out_of_range = 0;
    for s in students {
        let (student_id, created) = ensure_student(tx, class_id, &s.name, s.ra.as_deref())?;
        new_students += u32::from(created);
        let notes = if s.blocks > 1 {
            format!(
                "{} matrículas na turma no boletim (notas combinadas).",
                s.blocks
            )
        } else {
            String::new()
        };
        tx.execute(
            "UPDATE class_students SET notes = ?1 WHERE class_id = ?2 AND student_id = ?3",
            params![notes, class_id, student_id],
        )?;

        for subj in &s.subjects {
            let subject = &subjects[&key(&subj.name)];
            ensure_enrollment(tx, subject.id, student_id)?;
            let periods = subject.periods.iter().zip(&subject.classes);
            for (rec, (&assessment, &class_level)) in subj.periods.iter().zip(periods) {
                if let Some(score) = rec.grade.score() {
                    if (0.0..=max_score).contains(&score) {
                        upsert_grade(tx, assessment, student_id, score)?;
                    } else {
                        out_of_range += 1;
                    }
                }
                if rec.absences.is_some() || rec.attendance_pct.is_some() {
                    let absences = rec.absences.unwrap_or(0);
                    let own_classes = match rec.attendance_pct {
                        Some(pct) => classes_for(absences, pct, class_level),
                        None => class_level,
                    };
                    upsert_period(
                        tx,
                        assessment,
                        student_id,
                        absences,
                        rec.compensated.unwrap_or(0),
                        own_classes,
                    )?;
                }
            }
        }
    }
    recompute_class(tx, class_id)?;

    if out_of_range > 0 {
        warnings.push(format!(
            "{out_of_range} nota(s) acima da nota máxima configurada foram ignoradas."
        ));
    }
    Ok(ImportReport {
        kind: ImportKind::Boletim,
        class_id,
        class_name: first.class_name.clone(),
        students: students.len() as u32,
        new_students,
        subjects: subject_names.len() as u32,
        warnings,
    })
}

/// Disciplina da turma já gravada: id, avaliações (bimestres) e aulas dadas
/// de cada bimestre.
struct ClassSubject {
    id: Id,
    periods: Vec<Id>,
    classes: Vec<Option<u32>>,
}

fn class_key(name: &str, school: &str, year: &str) -> String {
    format!("{}|{}|{}", key(name), school_key(school), key(year))
}

fn ensure_class(tx: &Transaction, name: &str, school: &str, year: &str) -> AppResult<Id> {
    let k = class_key(name, school, year);
    if let Some(id) = tx
        .query_row("SELECT id FROM classes WHERE match_key = ?1", [&k], |r| {
            r.get(0)
        })
        .optional()?
    {
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO classes (name, school, year, match_key) VALUES (?1, ?2, ?3, ?4)",
        params![name.trim(), school.trim(), year.trim(), k],
    )?;
    Ok(tx.last_insert_rowid())
}

fn ensure_subject(tx: &Transaction, class_id: Id, name: &str, year: &str) -> AppResult<Id> {
    let existing: Vec<(Id, String)> = tx
        .prepare("SELECT id, name FROM subjects WHERE class_id = ?1")?
        .query_map([class_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    if let Some((id, _)) = existing.iter().find(|(_, n)| key(n) == key(name)) {
        return Ok(*id);
    }
    tx.execute(
        "INSERT INTO subjects (name, term, total_classes, class_id) VALUES (?1, ?2, 0, ?3)",
        params![name.trim(), year.trim(), class_id],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Garante as avaliações "1º Bim" a "4º Bim" (peso 1) e devolve seus ids.
fn ensure_periods(tx: &Transaction, subject_id: Id) -> AppResult<Vec<Id>> {
    let mut ids: Vec<Id> = tx
        .prepare("SELECT id FROM assessments WHERE subject_id = ?1 ORDER BY position, id")?
        .query_map([subject_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for p in ids.len()..PERIODS {
        tx.execute(
            "INSERT INTO assessments (subject_id, name, weight, position) VALUES (?1, ?2, 1, ?3)",
            params![subject_id, format!("{}º Bim", p + 1), p as i64 + 1],
        )?;
        ids.push(tx.last_insert_rowid());
    }
    ids.truncate(PERIODS);
    Ok(ids)
}

/// Encontra o aluno pelo RA ou pelo nome dentro da turma; cria se não existir.
fn ensure_student(
    tx: &Transaction,
    class_id: Id,
    name: &str,
    ra: Option<&str>,
) -> AppResult<(Id, bool)> {
    let mut found: Option<Id> = match ra {
        Some(ra) => tx
            .query_row("SELECT id FROM students WHERE ra = ?1", [ra], |r| r.get(0))
            .optional()?,
        None => None,
    };
    if found.is_none() {
        let members: Vec<(Id, String)> = tx
            .prepare(
                "SELECT s.id, s.name FROM class_students cs JOIN students s ON s.id = cs.student_id
                 WHERE cs.class_id = ?1",
            )?
            .query_map([class_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        found = members
            .into_iter()
            .find(|(_, n)| key(n) == key(name))
            .map(|(id, _)| id);
    }
    let (id, created) = match found {
        Some(id) => (id, false),
        None => {
            tx.execute(
                "INSERT INTO students (name, ra) VALUES (?1, ?2)",
                params![name.trim(), ra],
            )?;
            (tx.last_insert_rowid(), true)
        }
    };
    if let Some(ra) = ra {
        tx.execute(
            "UPDATE students SET ra = ?1 WHERE id = ?2 AND ra IS NULL",
            params![ra, id],
        )?;
    }
    tx.execute(
        "INSERT OR IGNORE INTO class_students (class_id, student_id) VALUES (?1, ?2)",
        [class_id, id],
    )?;
    Ok((id, created))
}

fn ensure_enrollment(tx: &Transaction, subject_id: Id, student_id: Id) -> AppResult<()> {
    tx.execute(
        "INSERT OR IGNORE INTO enrollments (subject_id, student_id) VALUES (?1, ?2)",
        [subject_id, student_id],
    )?;
    Ok(())
}

fn upsert_grade(tx: &Transaction, assessment: Id, student: Id, score: f64) -> AppResult<()> {
    tx.execute(
        "INSERT INTO grades (assessment_id, student_id, score) VALUES (?1, ?2, ?3)
         ON CONFLICT(assessment_id, student_id) DO UPDATE SET score = excluded.score",
        params![assessment, student, score],
    )?;
    Ok(())
}

fn upsert_period(
    tx: &Transaction,
    assessment: Id,
    student: Id,
    absences: u32,
    compensated: u32,
    classes: Option<u32>,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO period_records (assessment_id, student_id, absences, compensated, classes)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(assessment_id, student_id) DO UPDATE SET
             absences = excluded.absences,
             compensated = excluded.compensated,
             classes = COALESCE(excluded.classes, period_records.classes)",
        params![assessment, student, absences, compensated, classes],
    )?;
    Ok(())
}

/// Atualiza a carga horária das disciplinas e as faltas totais de cada
/// aluno a partir dos registros por bimestre.
fn recompute_class(tx: &Transaction, class_id: Id) -> AppResult<()> {
    tx.execute(
        "UPDATE subjects SET total_classes = COALESCE(
             (SELECT SUM(classes_given) FROM assessments WHERE subject_id = subjects.id), 0)
         WHERE class_id = ?1",
        [class_id],
    )?;
    tx.execute(
        "UPDATE enrollments SET absences = COALESCE(
             (SELECT SUM(MAX(pr.absences - pr.compensated, 0))
              FROM period_records pr JOIN assessments a ON a.id = pr.assessment_id
              WHERE a.subject_id = enrollments.subject_id
                AND pr.student_id = enrollments.student_id), 0)
         WHERE subject_id IN (SELECT id FROM subjects WHERE class_id = ?1)",
        [class_id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use edu_core::model::{AttendanceSource, ClassPanel, CouncilDecision};
    use edu_import::{boletim, mapao};

    use crate::db::Db;

    const HEADER: &str = "Disciplina 1º Bimestre 2º Bimestre 3º Bimestre 4º Bimestre CF\n\
        N F %Freq AC N F %Freq AC N F %Freq AC N F %Freq AC N F %Freq AC\n";

    fn page(name: &str, ra: &str, rows: &str) -> String {
        format!(
            "Nome do Aluno: {name} RA: {ra} /SP Ano Letivo: 2026\n\
             Diretoria: CIDADE Escola: 99999 - ESCOLA EXEMPLO\n\
             Tipo de Ensino: ENSINO FUNDAMENTAL Turma: 6º ANO A TARDE ANUAL\n{HEADER}{rows}\nSiglas\n"
        )
    }

    /// Boletim do 3º bimestre: 20 aulas por bimestre em cada disciplina.
    fn boletim_3bim() -> boletim::Boletim {
        boletim::parse_pages(&[
            page(
                "ANA EXEMPLO",
                "000000000001-1",
                "ARTE 8 2 90% - 6 - 100% - 7 - 100% - - - - - - 2 97% -\n\
                 MATEMATICA 3 4 80% - 4 - 100% - 3 - 100% - - - - - - 4 93% -\n",
            ),
            page(
                "BRUNO EXEMPLO",
                "000000000002-2",
                "ARTE 5 10 50% - 5 6 70% - 5 5 75% - - - - - - 21 65% -\n\
                 MATEMATICA 6 1 95% - 7 - 100% - 6 2 90% - - - - - - 3 95% -\n",
            ),
        ])
        .unwrap()
    }

    #[test]
    fn boletim_creates_class_and_panel() {
        let mut db = Db::in_memory().unwrap();
        let reports = db.import_boletim(&boletim_3bim()).unwrap();
        assert_eq!(reports.len(), 1);
        let r = &reports[0];
        assert_eq!((r.students, r.new_students, r.subjects), (2, 2, 2));

        let classes = db.classes().unwrap();
        assert_eq!(classes.len(), 1);
        assert_eq!(classes[0].name, "6º ANO A TARDE ANUAL");

        let p = db.class_panel(r.class_id).unwrap();
        assert_eq!(p.periods, ["1º Bim", "2º Bim", "3º Bim", "4º Bim"]);
        // Em Matemática ninguém faltou no 2º bimestre: sem como deduzir as
        // aulas, esse bimestre fica fora da carga horária e da frequência.
        assert_eq!(
            p.subjects
                .iter()
                .map(|s| s.total_classes)
                .collect::<Vec<_>>(),
            [60, 40]
        );
        let ana = &p.rows[0];
        assert_eq!(ana.student.ra.as_deref(), Some("000000000001-1/SP"));
        assert_eq!(ana.cells[1].scores, [Some(3.0), Some(4.0), Some(3.0), None]);
        // Matemática com média parcial 3,3: em andamento, em risco.
        assert_eq!(
            (
                ana.summary.failing,
                ana.summary.at_risk,
                ana.summary.pending
            ),
            (0, 1, 2)
        );
        assert_eq!(ana.attendance_source, AttendanceSource::Estimated);
        // 6 faltas em 100 aulas conhecidas.
        assert!((ana.summary.attendance.unwrap() - 0.94).abs() < 1e-9);
        // Bruno: 24 faltas em 100 aulas = 76%.
        assert!((p.rows[1].summary.attendance.unwrap() - 0.76).abs() < 1e-9);
        assert!(p.warnings.iter().any(|w| w.message.contains("estimada")));
        assert!(p.warnings.iter().any(|w| w.message.contains("pendentes")));
    }

    #[test]
    fn reimport_with_fourth_bimester_updates_without_duplicates() {
        let mut db = Db::in_memory().unwrap();
        db.import_boletim(&boletim_3bim()).unwrap();
        let full = boletim::parse_pages(&[page(
            "ANA EXEMPLO",
            "000000000001-1",
            "ARTE 8 2 90% - 6 - 100% - 7 - 100% - 9 - 100% - - 2 98% -\n\
             MATEMATICA 3 4 80% - 4 - 100% - 3 - 100% - 5 - 100% - - 4 95% -\n",
        )])
        .unwrap();
        let r = db.import_boletim(&full).unwrap().remove(0);
        assert_eq!(r.new_students, 0);

        let p = db.class_panel(r.class_id).unwrap();
        assert_eq!(db.classes().unwrap().len(), 1);
        assert_eq!(p.subjects.len(), 2);
        assert_eq!(p.rows.len(), 2); // Bruno continua lá
        let ana = &p.rows[0];
        // Matemática (3+4+3+5)/4 = 3,75 → 3,8: vermelho. Arte 7,5: aprovada.
        assert_eq!(ana.cells[1].outcome.as_ref().unwrap().average, Some(3.8));
        assert_eq!((ana.summary.failing, ana.summary.pending), (1, 0));
    }

    #[test]
    fn mapao_adds_status_official_attendance_and_bimester() {
        let mut db = Db::in_memory().unwrap();
        let class_id = db.import_boletim(&boletim_3bim()).unwrap()[0].class_id;

        let s = |v: &str| v.to_owned();
        let grid = vec![
            vec![s("Ano Letivo:"), s("2026")],
            vec![s("Escola:"), s("Escola Exemplo")],
            vec![s("Turma:"), s("6º ANO A TARDE ANUAL")],
            vec![s("Tipo Fechamento:"), s("Conselho Quarto Bimestre")],
            vec![
                s("ALUNO"),
                s("SITUAÇÃO"),
                s("ARTE\n1813"),
                s(""),
                s(""),
                s(""),
                s("TOTAL"),
                s(""),
                s(""),
                s(""),
            ],
            vec![
                s(""),
                s(""),
                s("Nº"),
                s("M"),
                s("F"),
                s("AC"),
                s("TF"),
                s("Fre(%)"),
                s("FT An"),
                s("Fre An(%)"),
            ],
            vec![
                s("ANA EXEMPLO"),
                s("Ativo"),
                s("1"),
                s("9"),
                s("0"),
                s("0"),
                s("0"),
                s("100%"),
                s("2"),
                s("98%"),
            ],
            vec![
                s("BRUNO EXEMPLO"),
                s("Transferido"),
                s("2"),
                s("-"),
                s("0"),
                s("0"),
                s("0"),
                s("100%"),
                s("30"),
                s("75%"),
            ],
            vec![s(" "), s(" "), s("Aulas Dadas: 22")],
            vec![s("Legenda")],
        ];
        let m = mapao::parse_grid(&grid).unwrap();
        let r = db.import_mapao(&m).unwrap();
        assert_eq!(r.class_id, class_id, "casou com a turma do boletim");
        assert_eq!(r.new_students, 0, "casou os alunos pelo nome");

        let p = db.class_panel(class_id).unwrap();
        let ana = &p.rows[0];
        assert_eq!(ana.cells[0].scores[3], Some(9.0));
        assert_eq!(ana.attendance_source, AttendanceSource::Exact);
        assert_eq!(ana.summary.attendance, Some(0.98));
        // Aulas do 4º bimestre vieram exatas do mapão: 20 + 20 + 20 + 22.
        assert_eq!(p.subjects[0].total_classes, 82);
        let bruno = &p.rows[1];
        assert!(!bruno.active);
        assert_eq!(bruno.status, "Transferido");
        // Transferidos aparecem na lista, não como aviso.
        assert!(p
            .warnings
            .iter()
            .all(|w| w.student.as_deref() != Some("BRUNO EXEMPLO")));
    }

    #[test]
    fn mapao_duplicate_rows_use_active_enrollment() {
        let mut db = Db::in_memory().unwrap();
        let s = |v: &str| v.to_owned();
        let row = |name: &str, status: &str, m: &str, fre: &str| {
            vec![
                s(name),
                s(status),
                s("1"),
                s(m),
                s("0"),
                s("0"),
                s("0"),
                s("100%"),
                s("0"),
                s(fre),
            ]
        };
        let grid = vec![
            vec![s("Ano Letivo:"), s("2026")],
            vec![s("Turma:"), s("7º ANO B")],
            vec![s("Tipo Fechamento:"), s("Conselho Quarto Bimestre")],
            vec![
                s("ALUNO"),
                s("SITUAÇÃO"),
                s("ARTE"),
                s(""),
                s(""),
                s(""),
                s("TOTAL"),
            ],
            vec![
                s(""),
                s(""),
                s("Nº"),
                s("M"),
                s("F"),
                s("AC"),
                s("TF"),
                s("Fre(%)"),
                s("FT An"),
                s("Fre An(%)"),
            ],
            row("CARLA EXEMPLO", "Ativo", "6", "78%"),
            row("CARLA EXEMPLO", "Não Comparecimento", "-", "55%"),
            row("DIEGO EXEMPLO", "Transferido", "-", "100%"),
            vec![s("Legenda")],
        ];
        let r = db.import_mapao(&mapao::parse_grid(&grid).unwrap()).unwrap();
        assert_eq!((r.students, r.new_students), (2, 2));
        let p = db.class_panel(r.class_id).unwrap();
        let carla = &p.rows[0];
        assert!(carla.active);
        assert_eq!(carla.summary.attendance, Some(0.78));
        assert_eq!(carla.cells[0].scores[3], Some(6.0));
        assert!(carla.notes.contains("2 vezes"));
        assert!(carla.notes.contains("nº 1 Ativo"), "{}", carla.notes);
        assert!(!p.rows[1].active);
    }

    /// Mapão fictício de uma disciplina: (nome, situação, nº, nota, F, AC, freq. anual).
    fn mapao_bimestre(
        closing: &str,
        rows: &[(&str, &str, &str, &str, &str, &str, &str)],
    ) -> mapao::Mapao {
        let s = |v: &str| v.to_owned();
        let mut grid = vec![
            vec![s("Ano Letivo:"), s("2026")],
            vec![s("Turma:"), s("6º ANO A")],
            vec![s("Tipo Fechamento:"), s(closing)],
            vec![
                s("ALUNO"),
                s("SITUAÇÃO"),
                s("ARTE"),
                s(""),
                s(""),
                s(""),
                s("TOTAL"),
            ],
            [
                "",
                "",
                "Nº",
                "M",
                "F",
                "AC",
                "TF",
                "Fre(%)",
                "FT An",
                "Fre An(%)",
            ]
            .map(s)
            .to_vec(),
        ];
        for &(name, status, n, m, f, ac, fre) in rows {
            grid.push(
                [name, status, n, m, f, ac, "0", "100%", "0", fre]
                    .map(s)
                    .to_vec(),
            );
        }
        grid.push(vec![s(" "), s(" "), s("Aulas Dadas: 20")]);
        grid.push(vec![s("Legenda")]);
        mapao::parse_grid(&grid).unwrap()
    }

    #[test]
    fn four_mapoes_in_any_order_build_the_year() {
        let mut db = Db::in_memory().unwrap();
        let b4 = mapao_bimestre(
            "Conselho Quarto Bimestre",
            &[
                ("ANA EXEMPLO", "Ativo", "1", "6", "3", "1", "93%"),
                ("BRUNO EXEMPLO", "Transferido", "2", "-", "-", "-", "80%"),
            ],
        );
        let early = |closing, grade| {
            mapao_bimestre(
                closing,
                &[
                    ("ANA EXEMPLO", "Ativo", "1", grade, "0", "0", "99%"),
                    ("BRUNO EXEMPLO", "Ativo", "2", "7", "0", "0", "99%"),
                ],
            )
        };
        // O 4º bimestre chega primeiro; os anteriores não podem desfazer a
        // situação nem a frequência anual dele.
        let class_id = db.import_mapao(&b4).unwrap().class_id;
        for (closing, grade) in [
            ("Conselho Primeiro Bimestre", "4"),
            ("Conselho Terceiro Bimestre", "3"),
            ("Conselho Segundo Bimestre", "5"),
        ] {
            let r = db.import_mapao(&early(closing, grade)).unwrap();
            assert_eq!((r.class_id, r.new_students), (class_id, 0));
        }

        let p = db.class_panel(class_id).unwrap();
        let ana = &p.rows[0];
        let cell = &ana.cells[0];
        assert_eq!(cell.scores, [Some(4.0), Some(5.0), Some(3.0), Some(6.0)]);
        // Soma 18 → 5º conceito 4,5: vermelho.
        assert_eq!(cell.outcome.as_ref().unwrap().average, Some(4.5));
        assert_eq!(ana.summary.failing, 1);
        assert_eq!(cell.absences[3], Some(3));
        assert_eq!(cell.compensated[3], Some(1));
        assert_eq!(cell.classes, [Some(20); 4]);
        assert_eq!((ana.number, ana.summary.attendance), (Some(1), Some(0.93)));

        let bruno = &p.rows[1];
        assert_eq!(bruno.status, "Transferido");
        assert!(!bruno.active);
        assert_eq!(bruno.summary.attendance, Some(0.80));
    }

    #[test]
    fn council_decision_is_saved_and_cleared() {
        let mut db = Db::in_memory().unwrap();
        let rows = [
            ("ANA EXEMPLO", "Ativo", "1", "6", "0", "0", "95%"),
            ("CAIO EXEMPLO", "Ativo", "2", "3", "0", "0", "95%"),
        ];
        let mut class_id = 0;
        for closing in [
            "Conselho Primeiro Bimestre",
            "Conselho Segundo Bimestre",
            "Conselho Terceiro Bimestre",
            "Conselho Quarto Bimestre",
        ] {
            class_id = db
                .import_mapao(&mapao_bimestre(closing, &rows))
                .unwrap()
                .class_id;
        }
        let undecided = |p: &ClassPanel| {
            p.warnings
                .iter()
                .find(|w| w.message.contains("sem decisão do conselho"))
                .map(|w| w.message.clone())
        };
        let p = db.class_panel(class_id).unwrap();
        assert!(undecided(&p).unwrap().starts_with("2 aluno"));

        let caio = p.rows[1].student.id;
        db.set_decision(class_id, caio, Some(CouncilDecision::Retained))
            .unwrap();
        let p = db.class_panel(class_id).unwrap();
        assert_eq!(p.rows[1].decision, Some(CouncilDecision::Retained));
        assert_eq!(p.rows[0].decision, None);
        assert!(undecided(&p).unwrap().starts_with("1 aluno"));

        db.set_decision(class_id, caio, None).unwrap();
        assert_eq!(db.class_panel(class_id).unwrap().rows[1].decision, None);
        assert!(matches!(
            db.set_decision(class_id, 9999, None),
            Err(crate::error::AppError::NotFound)
        ));
    }

    #[test]
    fn deleting_class_removes_everything() {
        let mut db = Db::in_memory().unwrap();
        let class_id = db.import_boletim(&boletim_3bim()).unwrap()[0].class_id;
        db.delete_class(class_id).unwrap();
        for table in [
            "classes",
            "subjects",
            "assessments",
            "grades",
            "period_records",
            "students",
        ] {
            let n: i64 = db
                .conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table} deveria estar vazia");
        }
    }
}
