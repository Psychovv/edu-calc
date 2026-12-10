//! Dedução das aulas dadas a partir das faltas e da % de frequência.
//!
//! O boletim não traz o número de aulas, só faltas e frequência. Como todos
//! os alunos de uma turma têm o mesmo número de aulas numa disciplina e
//! bimestre, procuramos o número que reproduz a % de quase todos eles.

/// % de frequência como a SED calcula: arredondada para o inteiro mais
/// próximo, com meio para cima.
pub fn pct(classes: u32, absences: u32) -> u32 {
    if classes == 0 {
        return 100;
    }
    let present = classes.saturating_sub(absences) as f64;
    (present * 100.0 / classes as f64 + 0.5 + 1e-9).floor() as u32
}

/// Maior número de aulas considerado (um bimestre tem em torno de 10 semanas).
const MAX_CLASSES: u32 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inference {
    pub classes: u32,
    /// Quantas observações batem com esse número.
    pub matched: usize,
    pub total: usize,
}

/// Encontra o número de aulas que reproduz a maior quantidade de pares
/// (faltas, % de frequência). Em empate, fica o menor número.
pub fn infer_classes(observations: &[(u32, u32)]) -> Option<Inference> {
    let max_absences = observations.iter().map(|&(f, _)| f).max()?;
    // Só % menores que 100 diferenciam os candidatos.
    if observations.iter().all(|&(_, p)| p >= 100) {
        return None;
    }
    (max_absences.max(1)..=MAX_CLASSES)
        .map(|a| Inference {
            classes: a,
            matched: observations
                .iter()
                .filter(|&&(f, p)| pct(a, f) == p)
                .count(),
            total: observations.len(),
        })
        .max_by(|x, y| x.matched.cmp(&y.matched).then(y.classes.cmp(&x.classes)))
}

/// Aulas de um aluno específico: o número da turma, se for coerente com a %
/// dele; senão, o menor número que reproduz a % (ex.: aluno que entrou no
/// meio do bimestre).
pub fn classes_for(absences: u32, pct_value: u32, class_level: Option<u32>) -> Option<u32> {
    if let Some(a) = class_level.filter(|&a| a >= absences && pct(a, absences) == pct_value) {
        return Some(a);
    }
    if pct_value >= 100 {
        return class_level;
    }
    (absences.max(1)..=MAX_CLASSES).find(|&a| pct(a, absences) == pct_value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pct_rounds_half_up() {
        assert_eq!(pct(21, 5), 76); // 76,19
        assert_eq!(pct(40, 10), 75);
        assert_eq!(pct(8, 1), 88); // 87,5
        assert_eq!(pct(21, 15), 29); // 28,57
        assert_eq!(pct(0, 0), 100);
    }

    #[test]
    fn infers_shared_class_count() {
        // Observações reais de uma turma: 21 aulas no bimestre.
        let obs = [(2, 90), (5, 76), (0, 100), (15, 29), (1, 95), (3, 86)];
        let inf = infer_classes(&obs).unwrap();
        assert_eq!(inf.classes, 21);
        assert_eq!(inf.matched, 6);
    }

    #[test]
    fn tolerates_outliers() {
        let mut obs = vec![(2, 95), (10, 75), (4, 90), (1, 98)]; // 40 aulas
        obs.push((3, 85)); // aluno que entrou no meio do bimestre
        let inf = infer_classes(&obs).unwrap();
        assert_eq!((inf.classes, inf.matched, inf.total), (40, 4, 5));
        assert_eq!(classes_for(2, 95, Some(40)), Some(40));
        assert_eq!(classes_for(3, 85, Some(40)), Some(20));
    }

    #[test]
    fn nothing_to_infer_without_absences() {
        assert_eq!(infer_classes(&[(0, 100), (0, 100)]), None);
        assert_eq!(infer_classes(&[]), None);
        assert_eq!(classes_for(0, 100, Some(30)), Some(30));
    }
}
