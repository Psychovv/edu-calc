//! Regras de avaliação configuráveis.
//!
//! Tudo que varia de instituição para instituição mora aqui, para que um pedido
//! novo do cliente vire configuração em vez de mudança no cálculo.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Conjunto de regras usado para calcular média, frequência e situação.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GradingRules {
    /// Nota máxima de uma avaliação (ex.: 10 ou 100).
    pub max_score: f64,
    /// Média mínima para aprovação direta.
    pub passing_average: f64,
    /// Frequência mínima, entre 0 e 1 (a LDB exige 0,75 no ensino básico).
    pub min_attendance: f64,
    /// Como a média é arredondada antes de ser comparada com os limites.
    pub rounding: Rounding,
    /// Política de recuperação.
    pub resit: ResitPolicy,
    /// Onde a frequência mínima é exigida: no total de aulas do aluno ou em
    /// cada disciplina. `default` mantém regras salvas por versões antigas.
    #[serde(default)]
    pub attendance_scope: AttendanceScope,
}

impl Default for GradingRules {
    /// Regra da rede estadual de SP usada pela cliente: notas 0–10, média
    /// anual (4 bimestres) mínima 5, sem recuperação no cálculo e
    /// frequência mínima de 75% sobre o total de aulas.
    fn default() -> Self {
        Self {
            max_score: 10.0,
            passing_average: 5.0,
            min_attendance: 0.75,
            rounding: Rounding::Decimals { places: 1 },
            resit: ResitPolicy::Disabled,
            attendance_scope: AttendanceScope::Overall,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AttendanceScope {
    /// Frequência somando as aulas de todas as disciplinas (regra da LDB).
    /// A situação de cada disciplina depende só da nota.
    #[default]
    Overall,
    /// Cada disciplina exige a frequência mínima; abaixo dela, reprova na disciplina.
    PerSubject,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Rounding {
    /// Sem arredondamento.
    None,
    /// Arredonda para N casas decimais.
    Decimals { places: u8 },
    /// Arredonda para o meio ponto mais próximo (6,3 → 6,5; 6,2 → 6,0).
    NearestHalf,
}

impl Rounding {
    pub fn apply(self, value: f64) -> f64 {
        match self {
            Rounding::None => value,
            Rounding::Decimals { places } => {
                let factor = 10f64.powi(i32::from(places));
                // O EPSILON evita que 6.45 vire 6.4 por causa da representação binária.
                ((value * factor) + EPSILON).round() / factor
            }
            Rounding::NearestHalf => ((value * 2.0) + EPSILON).round() / 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ResitPolicy {
    /// Não há recuperação: abaixo da média, reprova.
    Disabled,
    #[serde(rename_all = "camelCase")]
    Enabled {
        /// Média mínima para ter direito à recuperação.
        min_average: f64,
        /// Média final mínima para aprovação depois da recuperação.
        passing_average: f64,
        formula: ResitFormula,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResitFormula {
    /// A nota da recuperação substitui a média, se for maior.
    ReplaceIfHigher,
    /// Média final = (média + recuperação) / 2.
    AverageWithResit,
}

impl ResitFormula {
    pub fn apply(self, average: f64, resit: f64) -> f64 {
        match self {
            ResitFormula::ReplaceIfHigher => average.max(resit),
            ResitFormula::AverageWithResit => (average + resit) / 2.0,
        }
    }
}

/// Tolerância para comparações de ponto flutuante.
pub(crate) const EPSILON: f64 = 1e-9;

/// Problema de configuração das regras.
#[derive(Debug, Clone, PartialEq)]
pub struct RulesError(pub String);

impl std::fmt::Display for RulesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RulesError {}

impl GradingRules {
    /// Confere se as regras fazem sentido entre si.
    pub fn validate(&self) -> Result<(), RulesError> {
        let err = |m: &str| Err(RulesError(m.to_owned()));
        if !(self.max_score.is_finite() && self.max_score > 0.0) {
            return err("A nota máxima deve ser maior que zero.");
        }
        if !(0.0..=self.max_score).contains(&self.passing_average) {
            return err("A média de aprovação deve estar entre 0 e a nota máxima.");
        }
        if !(0.0..=1.0).contains(&self.min_attendance) {
            return err("A frequência mínima deve estar entre 0% e 100%.");
        }
        if let ResitPolicy::Enabled {
            min_average,
            passing_average,
            ..
        } = self.resit
        {
            if !(0.0..=self.passing_average).contains(&min_average) {
                return err(
                    "A média mínima para recuperação deve estar entre 0 e a média de aprovação.",
                );
            }
            if !(0.0..=self.max_score).contains(&passing_average) {
                return err("A média após recuperação deve estar entre 0 e a nota máxima.");
            }
        }
        Ok(())
    }

    /// Máximo de faltas permitido para uma carga de `total_classes` aulas.
    pub fn max_absences(&self, total_classes: u32) -> u32 {
        let allowed = f64::from(total_classes) * (1.0 - self.min_attendance);
        (allowed + EPSILON).floor() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_are_valid() {
        assert_eq!(GradingRules::default().validate(), Ok(()));
    }

    #[test]
    fn rounding() {
        assert_eq!(Rounding::Decimals { places: 1 }.apply(6.45), 6.5);
        assert_eq!(Rounding::Decimals { places: 1 }.apply(6.44), 6.4);
        assert_eq!(Rounding::Decimals { places: 0 }.apply(5.5), 6.0);
        assert_eq!(Rounding::NearestHalf.apply(6.24), 6.0);
        assert_eq!(Rounding::NearestHalf.apply(6.25), 6.5);
        assert_eq!(Rounding::NearestHalf.apply(6.8), 7.0);
        assert_eq!(Rounding::None.apply(6.123), 6.123);
    }

    #[test]
    fn max_absences_follows_min_attendance() {
        let rules = GradingRules::default();
        assert_eq!(rules.max_absences(80), 20);
        assert_eq!(rules.max_absences(60), 15);
        assert_eq!(rules.max_absences(10), 2); // 2,5 → 2
        assert_eq!(rules.max_absences(0), 0);
    }

    #[test]
    fn rejects_inconsistent_rules() {
        let rules = GradingRules {
            passing_average: 11.0,
            ..Default::default()
        };
        assert!(rules.validate().is_err());

        let rules = GradingRules {
            resit: ResitPolicy::Enabled {
                min_average: 7.0,
                passing_average: 5.0,
                formula: ResitFormula::ReplaceIfHigher,
            },
            ..Default::default()
        };
        assert!(rules.validate().is_err());
    }

    #[test]
    fn serializes_in_camel_case_with_tags() {
        let json = serde_json::to_value(GradingRules::default()).unwrap();
        assert_eq!(json["passingAverage"], 5.0);
        assert_eq!(json["rounding"]["kind"], "decimals");
        assert_eq!(json["resit"]["kind"], "disabled");
        assert_eq!(json["attendanceScope"], "overall");
    }

    #[test]
    fn rules_saved_without_attendance_scope_still_load() {
        let old = r#"{"maxScore":10,"passingAverage":6,"minAttendance":0.75,
            "rounding":{"kind":"none"},"resit":{"kind":"disabled"}}"#;
        let rules: GradingRules = serde_json::from_str(old).unwrap();
        assert_eq!(rules.attendance_scope, AttendanceScope::Overall);
    }
}
