//! Turmas: listagem, painel (todos os alunos × todas as disciplinas) e exclusão.

use std::collections::HashMap;

use edu_core::model::{
    AttendanceSource, ClassPanel, ClassPanelRow, ClassWarning, CouncilDecision, Id, SchoolClass,
    Student, Subject, SubjectCell,
};
use edu_core::{evaluate, overall_attendance, summarize, GradeEntry, StudentInput};
use edu_import::normalize::key;
use rusqlite::OptionalExtension;

use crate::db::{Db, DELETE_ORPHAN_STUDENTS};
use crate::error::{AppError, AppResult};

impl Db {
    pub fn classes(&self) -> AppResult<Vec<SchoolClass>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, school, year FROM classes ORDER BY year DESC, name")?;
        let rows = stmt.query_map([], class_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn delete_class(&mut self, id: Id) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        if tx.execute("DELETE FROM classes WHERE id = ?1", [id])? == 0 {
            return Err(AppError::NotFound);
        }
        tx.execute(DELETE_ORPHAN_STUDENTS, [])?;
        tx.commit()?;
        Ok(())
    }

    /// Grava (ou limpa, com `None`) a decisão do conselho para o aluno.
    pub fn set_decision(
        &mut self,
        class_id: Id,
        student_id: Id,
        decision: Option<CouncilDecision>,
    ) -> AppResult<()> {
        let value = decision.map_or("", CouncilDecision::as_str);
        let changed = self.conn.execute(
            "UPDATE class_students SET decision = ?1 WHERE class_id = ?2 AND student_id = ?3",
            rusqlite::params![value, class_id, student_id],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    pub fn class_panel(&self, class_id: Id) -> AppResult<ClassPanel> {
        let class = self
            .conn
            .query_row(
                "SELECT id, name, school, year FROM classes WHERE id = ?1",
                [class_id],
                class_from_row,
            )
            .optional()?
            .ok_or(AppError::NotFound)?;
        let rules = self.rules()?;

        let mut subjects: Vec<Subject> = self
            .subjects()?
            .into_iter()
            .filter(|s| s.class_id == Some(class_id))
            .collect();
        subjects.sort_by_key(|s| s.id);

        // Avaliações (bimestres) de cada disciplina: (id, nome, peso).
        let mut assessments: HashMap<Id, Vec<(Id, String, f64)>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT a.subject_id, a.id, a.name, a.weight FROM assessments a
                 JOIN subjects s ON s.id = a.subject_id
                 WHERE s.class_id = ?1 ORDER BY a.position, a.id",
            )?;
            let rows = stmt.query_map([class_id], |r| {
                Ok((r.get::<_, Id>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?)))
            })?;
            for row in rows {
                let (subject, a) = row?;
                assessments.entry(subject).or_default().push(a);
            }
        }
        let periods: Vec<String> = assessments
            .values()
            .max_by_key(|v| v.len())
            .map(|v| v.iter().map(|(_, n, _)| n.clone()).collect())
            .unwrap_or_default();

        let grades: HashMap<(Id, Id), f64> = self.pairs(
            "SELECT g.assessment_id, g.student_id, g.score FROM grades g
             JOIN assessments a ON a.id = g.assessment_id
             JOIN subjects s ON s.id = a.subject_id WHERE s.class_id = ?1",
            class_id,
        )?;
        let records: HashMap<(Id, Id), Record> = {
            let mut stmt = self.conn.prepare(
                "SELECT pr.assessment_id, pr.student_id, pr.classes, pr.absences, pr.compensated
                 FROM period_records pr JOIN assessments a ON a.id = pr.assessment_id
                 JOIN subjects s ON s.id = a.subject_id WHERE s.class_id = ?1",
            )?;
            let rows = stmt.query_map([class_id], |r| {
                Ok((
                    (r.get(0)?, r.get(1)?),
                    Record {
                        classes: r.get(2)?,
                        absences: r.get(3)?,
                        compensated: r.get(4)?,
                    },
                ))
            })?;
            rows.collect::<Result<_, _>>()?
        };
        let enrollments: HashMap<(Id, Id), (u32, Option<f64>)> = {
            let mut stmt = self.conn.prepare(
                "SELECT e.subject_id, e.student_id, e.absences, e.resit_score FROM enrollments e
                 JOIN subjects s ON s.id = e.subject_id WHERE s.class_id = ?1",
            )?;
            let rows = stmt.query_map([class_id], |r| {
                Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?)))
            })?;
            rows.collect::<Result<_, _>>()?
        };

        let members: Vec<Member> = self
            .conn
            .prepare(
                "SELECT s.id, s.name, s.ra, cs.status, cs.annual_attendance, cs.notes,
                        cs.number, cs.decision
                 FROM class_students cs JOIN students s ON s.id = cs.student_id
                 WHERE cs.class_id = ?1 ORDER BY s.name COLLATE NOCASE, s.id",
            )?
            .query_map([class_id], |r| {
                Ok(Member {
                    student: Student {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        ra: r.get(2)?,
                    },
                    status: r.get(3)?,
                    annual: r.get(4)?,
                    notes: r.get(5)?,
                    number: r.get(6)?,
                    decision: CouncilDecision::parse(&r.get::<_, String>(7)?),
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut rows = Vec::with_capacity(members.len());
        for Member {
            student,
            status,
            annual,
            notes,
            number,
            decision,
        } in members
        {
            let mut cells = Vec::with_capacity(subjects.len());
            let mut outcomes = Vec::new();
            let mut attendance_parts = Vec::new();
            for subject in &subjects {
                let list = assessments.get(&subject.id).map_or(&[][..], Vec::as_slice);
                let scores: Vec<Option<f64>> = list
                    .iter()
                    .map(|(a, _, _)| grades.get(&(*a, student.id)).copied())
                    .collect();
                let record = |a: &Id| records.get(&(*a, student.id));
                let absences = list.iter().map(|(a, _, _)| record(a).map(|r| r.absences));
                let compensated = list
                    .iter()
                    .map(|(a, _, _)| record(a).map(|r| r.compensated));
                let classes = list
                    .iter()
                    .map(|(a, _, _)| record(a).and_then(|r| r.classes));
                for (a, _, _) in list {
                    if let Some(&Record {
                        classes: Some(classes),
                        absences,
                        compensated,
                    }) = record(a)
                    {
                        attendance_parts.push((classes, absences.saturating_sub(compensated)));
                    }
                }
                let outcome = match enrollments.get(&(subject.id, student.id)) {
                    None => None,
                    Some(&(total_absences, resit_score)) => {
                        let input = StudentInput {
                            grades: list
                                .iter()
                                .zip(&scores)
                                .map(|((_, _, weight), &score)| GradeEntry {
                                    weight: *weight,
                                    score,
                                })
                                .collect(),
                            absences: total_absences,
                            total_classes: subject.total_classes,
                            resit_score,
                        };
                        let o = evaluate(&input, &rules)?;
                        outcomes.push(o.clone());
                        Some(o)
                    }
                };
                cells.push(SubjectCell {
                    scores,
                    absences: absences.collect(),
                    compensated: compensated.collect(),
                    classes: classes.collect(),
                    outcome,
                });
            }

            let (attendance, source) = match annual {
                Some(a) => (Some(a), AttendanceSource::Exact),
                None => match overall_attendance(attendance_parts) {
                    Some(a) => (Some(a), AttendanceSource::Estimated),
                    None => (None, AttendanceSource::Unavailable),
                },
            };
            let active = status.is_empty() || key(&status) == "ATIVO";
            rows.push(ClassPanelRow {
                summary: summarize(&outcomes, attendance, &rules),
                student,
                number,
                decision,
                status,
                active,
                notes,
                cells,
                attendance_source: source,
            });
        }

        let warnings = class_warnings(&rows);
        Ok(ClassPanel {
            class,
            subjects,
            periods,
            rows,
            warnings,
        })
    }

    fn pairs(&self, sql: &str, class_id: Id) -> AppResult<HashMap<(Id, Id), f64>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([class_id], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// Faltas de um aluno num bimestre de uma disciplina.
struct Record {
    classes: Option<u32>,
    absences: u32,
    compensated: u32,
}

struct Member {
    student: Student,
    status: String,
    annual: Option<f64>,
    notes: String,
    number: Option<u32>,
    decision: Option<CouncilDecision>,
}

/// Pontos a conferir antes de fechar o relatório da turma.
fn class_warnings(rows: &[ClassPanelRow]) -> Vec<ClassWarning> {
    let mut out = Vec::new();
    for r in rows.iter().filter(|r| !r.active) {
        out.push(ClassWarning {
            student: Some(r.student.name.clone()),
            message: format!(
                "Situação \"{}\" na secretaria. Fica fora dos totais; confira antes do relatório final.",
                r.status
            ),
        });
    }
    for r in rows.iter().filter(|r| !r.notes.is_empty()) {
        out.push(ClassWarning {
            student: Some(r.student.name.clone()),
            message: r.notes.clone(),
        });
    }
    let active: Vec<_> = rows.iter().filter(|r| r.active).collect();
    for r in &active {
        let has_grade = r.cells.iter().any(|c| c.scores.iter().any(Option::is_some));
        if !has_grade {
            out.push(ClassWarning {
                student: Some(r.student.name.clone()),
                message: "Nenhuma nota lançada (aluno novo na turma?).".into(),
            });
        }
    }
    let estimated = active
        .iter()
        .filter(|r| r.attendance_source == AttendanceSource::Estimated)
        .count();
    if estimated > 0 {
        out.push(ClassWarning {
            student: None,
            message: format!(
                "Frequência total de {estimated} aluno(s) estimada a partir do boletim (as aulas \
                 dadas foram deduzidas). Importe o mapão do 4º bimestre para usar a frequência oficial."
            ),
        });
    }
    let pending = active.iter().filter(|r| r.summary.pending > 0).count();
    // Só cobra a decisão quando as notas estão completas ou o conselho já começou.
    let undecided = active.iter().filter(|r| r.decision.is_none()).count();
    if undecided > 0 && (pending == 0 || undecided < active.len()) {
        out.push(ClassWarning {
            student: None,
            message: format!(
                "{undecided} aluno(s) ativo(s) ainda sem decisão do conselho (Promovido/Retido)."
            ),
        });
    }
    if pending > 0 {
        out.push(ClassWarning {
            student: None,
            message: format!(
                "{pending} aluno(s) ainda têm notas pendentes (ex.: 4º bimestre não lançado)."
            ),
        });
    }
    out
}

fn class_from_row(r: &rusqlite::Row) -> rusqlite::Result<SchoolClass> {
    Ok(SchoolClass {
        id: r.get(0)?,
        name: r.get(1)?,
        school: r.get(2)?,
        year: r.get(3)?,
    })
}
