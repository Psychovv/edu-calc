use serde::{Serialize, Serializer};

/// Erro devolvido aos comandos. Chega na interface como uma string legível.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Invalid(String),
    #[error("Registro não encontrado.")]
    NotFound,
    #[error("Erro no banco de dados: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Dados inválidos salvos no banco: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Erro ao acessar arquivos: {0}")]
    Io(#[from] std::io::Error),
}

impl AppError {
    pub fn invalid(msg: impl Into<String>) -> Self {
        Self::Invalid(msg.into())
    }
}

impl From<edu_core::RulesError> for AppError {
    fn from(e: edu_core::RulesError) -> Self {
        Self::Invalid(e.0)
    }
}

impl From<edu_core::GradingError> for AppError {
    fn from(e: edu_core::GradingError) -> Self {
        Self::Invalid(e.to_string())
    }
}

impl From<edu_import::ImportError> for AppError {
    fn from(e: edu_import::ImportError) -> Self {
        Self::Invalid(e.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
