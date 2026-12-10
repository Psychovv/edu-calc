//! Cálculo de média, frequência e situação de um aluno numa disciplina.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::rules::{AttendanceScope, GradingRules, ResitPolicy, EPSILON};

/// Uma avaliação com seu peso e a nota do aluno (se já lançada).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradeEntry {
    pub weight: f64,
    pub score: Option<f64>,
}

/// Tudo que é preciso para avaliar um aluno numa disciplina.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StudentInput {
    pub grades: Vec<GradeEntry>,
    pub absences: u32,
    /// Carga horária prevista, em aulas. Zero = frequência não controlada.
    pub total_classes: u32,
    pub resit_score: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Status {
    /// Ainda faltam notas.
    Pending,
    Approved,
    /// Ficou para recuperação e a nota da recuperação ainda não foi lançada.
    InResit,
    ApprovedAfterResit,
    FailedByGrade,
    FailedByAttendance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outcome {
    /// Média ponderada das notas lançadas até agora (já arredondada).
    /// Igual à média definitiva quando todas as notas foram lançadas.
    pub average: Option<f64>,
    /// `true` quando todas as avaliações têm nota.
    pub complete: bool,
    /// Média depois da recuperação, quando houve recuperação.
    pub final_average: Option<f64>,
    /// Frequência entre 0 e 1, ou `None` quando não há carga horária.
    pub attendance: Option<f64>,
    /// Faltas que o aluno ainda pode ter sem reprovar por frequência.
    pub absences_left: Option<u32>,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GradingError {
    ScoreOutOfRange { score: f64, max: f64 },
    InvalidWeight(f64),
}

impl std::fmt::Display for GradingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GradingError::ScoreOutOfRange { score, max } => {
                write!(f, "Nota {score} fora do intervalo de 0 a {max}.")
            }
            GradingError::InvalidWeight(w) => write!(f, "Peso inválido: {w}."),
        }
    }
}

impl std::error::Error for GradingError {}

/// Calcula a situação de um aluno.
///
/// Ordem das decisões:
/// 1. Só com `AttendanceScope::PerSubject`: faltas acima do máximo →
///    reprovado por falta. A carga horária é a prevista para o período, então
///    estourar o limite já é definitivo. Com `Overall`, a frequência é
///    informada mas avaliada no total do aluno (ver `summary`).
/// 2. Alguma nota não lançada → pendente (a média parcial é informada).
/// 3. Média ≥ média de aprovação → aprovado.
/// 4. Caso contrário, segue a política de recuperação.
pub fn evaluate(input: &StudentInput, rules: &GradingRules) -> Result<Outcome, GradingError> {
    let in_range = |s: f64| s.is_finite() && (0.0..=rules.max_score).contains(&s);
    for g in &input.grades {
        if !(g.weight.is_finite() && g.weight > 0.0) {
            return Err(GradingError::InvalidWeight(g.weight));
        }
        if let Some(s) = g.score.filter(|s| !in_range(*s)) {
            return Err(GradingError::ScoreOutOfRange {
                score: s,
                max: rules.max_score,
            });
        }
    }
    if let Some(s) = input.resit_score.filter(|s| !in_range(*s)) {
        return Err(GradingError::ScoreOutOfRange {
            score: s,
            max: rules.max_score,
        });
    }

    let (attendance, absences_left) = if input.total_classes > 0 {
        let total = f64::from(input.total_classes);
        let attended = f64::from(input.total_classes.saturating_sub(input.absences));
        let max = rules.max_absences(input.total_classes);
        (
            Some(attended / total),
            Some(max.saturating_sub(input.absences)),
        )
    } else {
        (None, None)
    };

    let (weighted, weights) = input
        .grades
        .iter()
        .filter_map(|g| g.score.map(|s| (s * g.weight, g.weight)))
        .fold((0.0, 0.0), |(a, b), (s, w)| (a + s, b + w));
    let average = (weights > 0.0).then(|| rules.rounding.apply(weighted / weights));
    let complete = !input.grades.is_empty() && input.grades.iter().all(|g| g.score.is_some());

    let outcome = |status, final_average| Outcome {
        average,
        complete,
        final_average,
        attendance,
        absences_left,
        status,
    };

    if let (Some(att), AttendanceScope::PerSubject) = (attendance, rules.attendance_scope) {
        if att + EPSILON < rules.min_attendance {
            return Ok(outcome(Status::FailedByAttendance, None));
        }
    }

    let avg = match average {
        Some(avg) if complete => avg,
        _ => return Ok(outcome(Status::Pending, None)),
    };

    if avg + EPSILON >= rules.passing_average {
        return Ok(outcome(Status::Approved, None));
    }

    match rules.resit {
        ResitPolicy::Disabled => Ok(outcome(Status::FailedByGrade, None)),
        ResitPolicy::Enabled { min_average, .. } if avg + EPSILON < min_average => {
            Ok(outcome(Status::FailedByGrade, None))
        }
        ResitPolicy::Enabled {
            passing_average,
            formula,
            ..
        } => match input.resit_score {
            None => Ok(outcome(Status::InResit, None)),
            Some(resit) => {
                let final_avg = rules.rounding.apply(formula.apply(avg, resit));
                let status = if final_avg + EPSILON >= passing_average {
                    Status::ApprovedAfterResit
                } else {
                    Status::FailedByGrade
                };
                Ok(outcome(status, Some(final_avg)))
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{ResitFormula, Rounding};

    /// Regras com recuperação e frequência por disciplina, para exercitar
    /// todos os caminhos do cálculo.
    fn full_rules() -> GradingRules {
        GradingRules {
            passing_average: 6.0,
            resit: ResitPolicy::Enabled {
                min_average: 4.0,
                passing_average: 5.0,
                formula: ResitFormula::AverageWithResit,
            },
            attendance_scope: AttendanceScope::PerSubject,
            ..GradingRules::default()
        }
    }

    fn grades(scores: &[(f64, Option<f64>)]) -> Vec<GradeEntry> {
        scores
            .iter()
            .map(|&(weight, score)| GradeEntry { weight, score })
            .collect()
    }

    fn student(scores: &[Option<f64>]) -> StudentInput {
        StudentInput {
            grades: scores
                .iter()
                .map(|&score| GradeEntry { weight: 1.0, score })
                .collect(),
            total_classes: 80,
            ..Default::default()
        }
    }

    fn eval(input: &StudentInput) -> Outcome {
        evaluate(input, &full_rules()).unwrap()
    }

    #[test]
    fn approved_with_simple_average() {
        let o = eval(&student(&[Some(7.0), Some(8.0), Some(6.0)]));
        assert_eq!(o.average, Some(7.0));
        assert!(o.complete);
        assert_eq!(o.status, Status::Approved);
        assert_eq!(o.attendance, Some(1.0));
        assert_eq!(o.absences_left, Some(20));
    }

    #[test]
    fn weighted_average() {
        // (5*1 + 8*2) / 3 = 7
        let input = StudentInput {
            grades: grades(&[(1.0, Some(5.0)), (2.0, Some(8.0))]),
            ..Default::default()
        };
        assert_eq!(eval(&input).average, Some(7.0));
    }

    #[test]
    fn exactly_on_passing_average_is_approved() {
        let o = eval(&student(&[Some(5.0), Some(7.0)]));
        assert_eq!(o.average, Some(6.0));
        assert_eq!(o.status, Status::Approved);
    }

    #[test]
    fn rounding_happens_before_comparison() {
        // 5.96 → 6.0 com uma casa decimal → aprovado.
        let input = StudentInput {
            grades: grades(&[(1.0, Some(5.92)), (1.0, Some(6.0))]),
            ..Default::default()
        };
        let o = eval(&input);
        assert_eq!(o.average, Some(6.0));
        assert_eq!(o.status, Status::Approved);
    }

    #[test]
    fn missing_grade_is_pending_with_partial_average() {
        let o = eval(&student(&[Some(8.0), None]));
        assert_eq!(o.status, Status::Pending);
        assert_eq!(o.average, Some(8.0));
        assert!(!o.complete);
    }

    #[test]
    fn no_assessments_is_pending() {
        let o = eval(&student(&[]));
        assert_eq!(o.status, Status::Pending);
        assert_eq!(o.average, None);
    }

    #[test]
    fn too_many_absences_fails_even_with_pending_grades() {
        let mut input = student(&[Some(10.0), None]);
        input.absences = 21;
        let o = eval(&input);
        assert_eq!(o.status, Status::FailedByAttendance);
        assert_eq!(o.absences_left, Some(0));
    }

    #[test]
    fn absences_at_limit_are_allowed() {
        let mut input = student(&[Some(7.0)]);
        input.absences = 20; // exatamente 75%
        assert_eq!(eval(&input).status, Status::Approved);
    }

    #[test]
    fn no_total_classes_means_attendance_not_tracked() {
        let mut input = student(&[Some(7.0)]);
        input.total_classes = 0;
        input.absences = 50;
        let o = eval(&input);
        assert_eq!(o.attendance, None);
        assert_eq!(o.status, Status::Approved);
    }

    #[test]
    fn below_resit_minimum_fails() {
        assert_eq!(
            eval(&student(&[Some(3.0), Some(4.0)])).status,
            Status::FailedByGrade
        );
    }

    #[test]
    fn resit_pending_then_approved_or_failed() {
        let mut input = student(&[Some(4.0), Some(5.0)]); // média 4,5
        assert_eq!(eval(&input).status, Status::InResit);

        input.resit_score = Some(6.0); // (4,5 + 6) / 2 = 5,25 → 5,3
        let o = eval(&input);
        assert_eq!(o.final_average, Some(5.3));
        assert_eq!(o.status, Status::ApprovedAfterResit);

        input.resit_score = Some(5.0); // (4,5 + 5) / 2 = 4,75 → 4,8
        assert_eq!(eval(&input).status, Status::FailedByGrade);
    }

    #[test]
    fn resit_replace_if_higher() {
        let rules = GradingRules {
            resit: ResitPolicy::Enabled {
                min_average: 0.0,
                passing_average: 6.0,
                formula: ResitFormula::ReplaceIfHigher,
            },
            ..full_rules()
        };
        let mut input = student(&[Some(2.0)]);
        input.resit_score = Some(6.5);
        let o = evaluate(&input, &rules).unwrap();
        assert_eq!(o.final_average, Some(6.5));
        assert_eq!(o.status, Status::ApprovedAfterResit);
    }

    #[test]
    fn resit_disabled_fails_below_average() {
        let rules = GradingRules {
            resit: ResitPolicy::Disabled,
            ..full_rules()
        };
        let o = evaluate(&student(&[Some(5.9)]), &rules).unwrap();
        assert_eq!(o.status, Status::FailedByGrade);
    }

    #[test]
    fn hundred_point_scale_and_half_rounding() {
        let rules = GradingRules {
            max_score: 100.0,
            passing_average: 60.0,
            rounding: Rounding::NearestHalf,
            resit: ResitPolicy::Disabled,
            ..full_rules()
        };
        let o = evaluate(&student(&[Some(59.8), Some(60.0)]), &rules).unwrap();
        assert_eq!(o.average, Some(60.0));
        assert_eq!(o.status, Status::Approved);
    }

    #[test]
    fn overall_scope_ignores_subject_attendance() {
        let mut input = student(&[Some(7.0)]);
        input.absences = 40;
        let o = evaluate(&input, &GradingRules::default()).unwrap();
        assert_eq!(o.attendance, Some(0.5));
        assert_eq!(o.status, Status::Approved);
    }

    #[test]
    fn client_default_rules() {
        // Média anual = (B1 + B2 + B3 + B4) / 4; vermelho abaixo de 5.
        let rules = GradingRules::default();
        let o = evaluate(
            &student(&[Some(5.0), Some(4.0), Some(6.0), Some(5.0)]),
            &rules,
        )
        .unwrap();
        assert_eq!(o.average, Some(5.0));
        assert_eq!(o.status, Status::Approved);
        let o = evaluate(
            &student(&[Some(5.0), Some(4.0), Some(5.0), Some(4.0)]),
            &rules,
        )
        .unwrap();
        assert_eq!(o.average, Some(4.5));
        assert_eq!(o.status, Status::FailedByGrade);
    }

    #[test]
    fn rejects_invalid_input() {
        let rules = full_rules();
        assert!(matches!(
            evaluate(&student(&[Some(11.0)]), &rules),
            Err(GradingError::ScoreOutOfRange { .. })
        ));
        let input = StudentInput {
            grades: grades(&[(0.0, Some(5.0))]),
            ..Default::default()
        };
        assert!(matches!(
            evaluate(&input, &rules),
            Err(GradingError::InvalidWeight(_))
        ));
    }
}
