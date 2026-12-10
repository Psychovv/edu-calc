//! Núcleo do EduCalc: regras de avaliação, cálculo de médias, frequência e
//! situação final. Não depende de interface nem de banco de dados, então pode
//! ser testado isoladamente e reaproveitado (ex.: compilado para WASM numa
//! versão web).

pub mod grading;
pub mod model;
pub mod rules;

pub use grading::{evaluate, GradeEntry, GradingError, Outcome, Status, StudentInput};
pub use rules::{GradingRules, ResitFormula, ResitPolicy, Rounding, RulesError};
