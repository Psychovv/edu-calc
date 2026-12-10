//! Tipos de dados trocados entre o backend (Tauri) e a interface.
//! Os equivalentes em TypeScript são gerados em `src/bindings` pelo `cargo test`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::grading::Outcome;

/// Identificador no banco. Exportado como `number` (cabe com folga em 2^53).
pub type Id = i64;

/// Disciplina/turma de um período (ex.: "Matemática — 2026.1").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Subject {
    #[ts(type = "number")]
    pub id: Id,
    pub name: String,
    /// Período letivo, texto livre (ex.: "2026.1", "1º bimestre").
    pub term: String,
    /// Carga horária prevista em aulas. Zero = não controla frequência.
    pub total_classes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SubjectInput {
    pub name: String,
    pub term: String,
    pub total_classes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Student {
    #[ts(type = "number")]
    pub id: Id,
    pub name: String,
}

/// Avaliação de uma disciplina (prova, trabalho, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assessment {
    #[ts(type = "number")]
    pub id: Id,
    pub name: String,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssessmentInput {
    pub name: String,
    pub weight: f64,
}

/// Uma linha do diário: o aluno, suas notas e o resultado calculado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GradebookRow {
    pub student: Student,
    /// Notas na mesma ordem de `Gradebook::assessments`.
    pub scores: Vec<Option<f64>>,
    pub absences: u32,
    pub resit_score: Option<f64>,
    pub outcome: Outcome,
}

/// Diário de classe completo de uma disciplina.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Gradebook {
    pub subject: Subject,
    pub assessments: Vec<Assessment>,
    pub rows: Vec<GradebookRow>,
}
