//! Leitura dos arquivos exportados pela Secretaria da Educação de SP (SED):
//!
//! - **Boletim Escolar em lote** (PDF): um aluno por página, com nota, faltas,
//!   % de frequência e ausências compensadas nos 4 bimestres.
//! - **Mapão** (xlsx): a turma inteira num bimestre, com a situação de cada
//!   aluno, as aulas dadas e a frequência anual.
//!
//! Este crate só interpreta os arquivos; gravar no banco é com o app.

pub mod attendance;
pub mod boletim;
pub mod mapao;
pub mod normalize;

/// Nota como aparece nos documentos.
#[derive(Debug, Clone, PartialEq)]
pub enum Grade {
    /// "-": não lançada.
    Missing,
    Score(f64),
    /// Menção/conceito (ET, ES, EP, AT, ...), sem valor numérico.
    Concept(String),
}

impl Grade {
    pub fn score(&self) -> Option<f64> {
        match self {
            Grade::Score(s) => Some(*s),
            _ => None,
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Grade::Missing)
    }
}

/// Siglas de menção que podem aparecer no lugar da nota.
pub(crate) const CONCEPTS: &[&str] = &["ET", "ES", "EP", "EXP", "AT", "AS", "AR", "AI"];

pub(crate) fn parse_grade(token: &str) -> Option<Grade> {
    let t = token.trim();
    if t.is_empty() || t == "-" {
        return Some(Grade::Missing);
    }
    if let Ok(v) = t.replace(',', ".").parse::<f64>() {
        return Some(Grade::Score(v));
    }
    CONCEPTS.contains(&t).then(|| Grade::Concept(t.to_owned()))
}

/// Número inteiro ou "-" (vazio).
pub(crate) fn parse_count(token: &str) -> Option<Option<u32>> {
    let t = token.trim();
    if t.is_empty() || t == "-" {
        return Some(None);
    }
    t.parse::<u32>().ok().map(Some)
}

/// Porcentagem "95%" ou "-".
pub(crate) fn parse_pct(token: &str) -> Option<Option<u32>> {
    let t = token.trim();
    if t.is_empty() || t == "-" {
        return Some(None);
    }
    t.strip_suffix('%')?.trim().parse::<u32>().ok().map(Some)
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("Não foi possível ler o PDF: {0}")]
    Pdf(String),
    #[error("Não foi possível ler a planilha: {0}")]
    Spreadsheet(String),
    #[error("O arquivo não parece ser um {expected} da Secretaria da Educação: {detail}")]
    Format {
        expected: &'static str,
        detail: String,
    },
}
