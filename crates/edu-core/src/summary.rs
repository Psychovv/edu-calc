//! Resumo de um aluno considerando todas as disciplinas da turma.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::grading::{Outcome, Status};
use crate::rules::{GradingRules, EPSILON};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StudentSummary {
    /// Disciplinas "no vermelho": média final abaixo da média de aprovação.
    pub failing: u32,
    /// Disciplinas ainda em andamento cuja média parcial está abaixo da média.
    pub at_risk: u32,
    /// Disciplinas com notas faltando.
    pub pending: u32,
    /// Frequência no total de aulas, entre 0 e 1.
    pub attendance: Option<f64>,
    /// `true` quando a frequência total está abaixo da mínima.
    pub low_attendance: bool,
}

pub fn summarize(
    outcomes: &[Outcome],
    attendance: Option<f64>,
    rules: &GradingRules,
) -> StudentSummary {
    let mut s = StudentSummary {
        failing: 0,
        at_risk: 0,
        pending: 0,
        attendance,
        low_attendance: attendance.is_some_and(|a| a + EPSILON < rules.min_attendance),
    };
    for o in outcomes {
        match o.status {
            Status::FailedByGrade | Status::InResit | Status::FailedByAttendance => s.failing += 1,
            Status::Pending => {
                s.pending += 1;
                if o.average
                    .is_some_and(|a| a + EPSILON < rules.passing_average)
                {
                    s.at_risk += 1;
                }
            }
            Status::Approved | Status::ApprovedAfterResit => {}
        }
    }
    s
}

/// Frequência total a partir de pares (aulas dadas, faltas) de cada disciplina/período.
pub fn overall_attendance(parts: impl IntoIterator<Item = (u32, u32)>) -> Option<f64> {
    let (classes, absences) = parts.into_iter().fold((0u64, 0u64), |(c, a), (pc, pa)| {
        (c + u64::from(pc), a + u64::from(pa.min(pc)))
    });
    (classes > 0).then(|| (classes - absences) as f64 / classes as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(status: Status, average: Option<f64>) -> Outcome {
        Outcome {
            average,
            complete: status != Status::Pending,
            final_average: None,
            attendance: None,
            absences_left: None,
            status,
        }
    }

    #[test]
    fn counts_failing_at_risk_and_pending() {
        let rules = GradingRules::default();
        let outcomes = [
            outcome(Status::Approved, Some(7.0)),
            outcome(Status::FailedByGrade, Some(3.0)),
            outcome(Status::FailedByGrade, Some(4.5)),
            outcome(Status::Pending, Some(4.0)),
            outcome(Status::Pending, Some(8.0)),
            outcome(Status::Pending, None),
        ];
        let s = summarize(&outcomes, Some(0.74), &rules);
        assert_eq!((s.failing, s.at_risk, s.pending), (2, 1, 3));
        assert!(s.low_attendance);
        assert!(!summarize(&outcomes, Some(0.75), &rules).low_attendance);
        assert!(!summarize(&outcomes, None, &rules).low_attendance);
    }

    #[test]
    fn overall_attendance_weights_by_classes() {
        // 40 aulas com 10 faltas + 20 aulas com 0 faltas = 50/60.
        let a = overall_attendance([(40, 10), (20, 0)]).unwrap();
        assert!((a - 50.0 / 60.0).abs() < 1e-12);
        assert_eq!(overall_attendance([(10, 15)]), Some(0.0)); // faltas limitadas às aulas
        assert_eq!(overall_attendance([]), None);
    }
}
