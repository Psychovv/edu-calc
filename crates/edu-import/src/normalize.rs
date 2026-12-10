//! Normalização de nomes para casar alunos, turmas e disciplinas entre
//! arquivos diferentes ("ORIENTAÇÃO DE ESTUDO – LÍNGUA" e
//! "ORIENTAÇAO DE ESTUDO - LINGUA" são a mesma disciplina).

/// Chave de comparação: maiúsculas, sem acentos, travessões viram hífen e
/// espaços repetidos viram um só.
pub fn key(s: &str) -> String {
    let mapped: String = s
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'ª' => 'A',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'º' | '°' => {
                'O'
            }
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ç' | 'Ç' => 'C',
            'ñ' | 'Ñ' => 'N',
            '–' | '—' | '‐' | '‑' | '−' => '-',
            c => c.to_ascii_uppercase(),
        })
        .collect();
    let spaced = mapped.replace('-', " - ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Chave de escola sem o código da SED na frente ("12661 - RODRIGUES ALVES").
pub fn school_key(s: &str) -> String {
    let k = key(s);
    match k.split_once(" - ") {
        Some((code, rest)) if code.chars().all(|c| c.is_ascii_digit()) => rest.to_owned(),
        _ => k,
    }
}

/// Junta espaços e quebras de linha num espaço só, preservando a grafia.
pub fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subject_names_from_both_files_match() {
        assert_eq!(
            key("ORIENTAÇÃO DE ESTUDO – LÍNGUA\nPORTUGUESA"),
            key("ORIENTAÇAO DE ESTUDO - LINGUA PORTUGUESA")
        );
        assert_eq!(key("REDAÇÃO E LEITURA"), key("REDAÇAO E LEITURA"));
        assert_eq!(key("6º ANO A"), "6O ANO A");
    }

    #[test]
    fn school_code_is_ignored() {
        assert_eq!(
            school_key("12661 - RODRIGUES ALVES CONSELHEIRO"),
            school_key("Rodrigues Alves Conselheiro")
        );
    }
}
