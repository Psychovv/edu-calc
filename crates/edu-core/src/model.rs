//! Tipos de dados trocados entre o backend (Tauri) e a interface.
//! Os equivalentes em TypeScript são gerados em `src/bindings` pelo `cargo test`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::grading::Outcome;
use crate::summary::StudentSummary;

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
    /// Turma à qual a disciplina pertence (disciplinas importadas).
    #[ts(type = "number | null")]
    pub class_id: Option<Id>,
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
    /// Registro do Aluno (SED-SP), quando conhecido.
    pub ra: Option<String>,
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

/// Turma (ex.: "6º ANO A TARDE ANUAL"), criada pela importação.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SchoolClass {
    #[ts(type = "number")]
    pub id: Id,
    pub name: String,
    pub school: String,
    pub year: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AttendanceSource {
    /// Frequência anual informada pelo mapão.
    Exact,
    /// Calculada a partir das faltas e aulas deduzidas do boletim.
    Estimated,
    Unavailable,
}

/// Situação de um aluno numa disciplina da turma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SubjectCell {
    /// Notas por período (bimestre), na ordem de `ClassPanel::periods`.
    pub scores: Vec<Option<f64>>,
    /// Faltas por período, como vieram da SED (sem descontar as compensadas).
    pub absences: Vec<Option<u32>>,
    /// Ausências compensadas por período.
    pub compensated: Vec<Option<u32>>,
    /// Aulas dadas por período (exatas do mapão ou estimadas do boletim).
    pub classes: Vec<Option<u32>>,
    /// `None` quando o aluno não cursa a disciplina.
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClassPanelRow {
    pub student: Student,
    /// Número de chamada (do mapão mais recente).
    pub number: Option<u32>,
    /// Situação na secretaria (Ativo, Transferido, ...).
    pub status: String,
    pub active: bool,
    /// Observações da importação (ex.: duas matrículas na turma).
    pub notes: String,
    /// Uma célula por disciplina, na ordem de `ClassPanel::subjects`.
    pub cells: Vec<SubjectCell>,
    pub summary: StudentSummary,
    pub attendance_source: AttendanceSource,
    /// Decisão do conselho de classe; `None` enquanto não decidida.
    pub decision: Option<CouncilDecision>,
}

/// Decisão do conselho de classe para o aluno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CouncilDecision {
    Promoted,
    Retained,
}

impl CouncilDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Promoted => "promoted",
            Self::Retained => "retained",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "promoted" => Some(Self::Promoted),
            "retained" => Some(Self::Retained),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClassWarning {
    /// Aluno a que o aviso se refere, se for o caso.
    pub student: Option<String>,
    pub message: String,
}

/// Painel da turma: todos os alunos, todas as disciplinas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClassPanel {
    pub class: SchoolClass,
    pub subjects: Vec<Subject>,
    pub periods: Vec<String>,
    pub rows: Vec<ClassPanelRow>,
    /// Pontos a conferir antes de fechar o relatório da turma.
    pub warnings: Vec<ClassWarning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ImportKind {
    Boletim,
    Mapao,
}

/// Resultado de uma importação, mostrado ao usuário.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportReport {
    pub kind: ImportKind,
    #[ts(type = "number")]
    pub class_id: Id,
    pub class_name: String,
    pub students: u32,
    pub new_students: u32,
    pub subjects: u32,
    pub warnings: Vec<String>,
}
