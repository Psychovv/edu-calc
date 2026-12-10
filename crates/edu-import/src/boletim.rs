//! Boletim Escolar em lote (PDF da SED-SP), um aluno por página.
//!
//! O texto extraído de cada página tem esta forma (uma linha por disciplina,
//! com 5 grupos de 4 colunas: 1º a 4º bimestre e CF, cada um com N, F, %Freq
//! e AC). Nomes longos de disciplina quebram em duas linhas:
//!
//! ```text
//! Nome do Aluno: FULANO DE TAL RA: 000123456789-0 /SP Ano Letivo: 2026
//! Diretoria: GUARATINGUETA Escola: 12661 - ESCOLA EXEMPLO
//! Tipo de Ensino: NOVO ENSINO MÉDIO Turma: 3ª SERIE M4 NOITE ANUAL
//! Disciplina 1º Bimestre 2º Bimestre 3º Bimestre 4º Bimestre CF
//! N F %Freq AC N F %Freq AC N F %Freq AC N F %Freq AC N F %Freq AC
//! BIOLOGIA 8 2 90% - 6 - 100% - 4 2 91% - - - - - - 4 94% -
//! ORIENTAÇÃO DE ESTUDO – LÍNGUA
//! PORTUGUESA 7 - 100% - 7 2 90% - 8 - 100% - - - - - - 2 97% -
//! ```
//!
//! Um aluno com duas matrículas na turma tem dois blocos (Diretoria... +
//! tabela) na mesma página; os blocos são combinados.

use crate::normalize::{clean, key};
use crate::{parse_count, parse_grade, parse_pct, Grade, ImportError};

/// Bimestres por ano.
pub const PERIODS: usize = 4;
/// Grupos de colunas por linha: 4 bimestres + CF (Conselho Final).
const GROUPS: usize = PERIODS + 1;
const VALUES_PER_ROW: usize = GROUPS * 4;

#[derive(Debug, Clone, PartialEq)]
pub struct PeriodRecord {
    pub grade: Grade,
    pub absences: Option<u32>,
    pub attendance_pct: Option<u32>,
    pub compensated: Option<u32>,
}

impl PeriodRecord {
    pub fn empty() -> Self {
        Self {
            grade: Grade::Missing,
            absences: None,
            attendance_pct: None,
            compensated: None,
        }
    }

    pub fn has_data(&self) -> bool {
        !self.grade.is_missing()
            || self.absences.is_some()
            || self.attendance_pct.is_some()
            || self.compensated.is_some()
    }

    /// Faltas que contam para a frequência (faltas − compensadas).
    pub fn effective_absences(&self) -> u32 {
        self.absences
            .unwrap_or(0)
            .saturating_sub(self.compensated.unwrap_or(0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubjectRecord {
    pub name: String,
    /// Sempre `PERIODS` itens: 1º a 4º bimestre.
    pub periods: Vec<PeriodRecord>,
    /// Nota do Conselho Final ("quinto conceito"), quando já existe.
    pub final_grade: Grade,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoletimStudent {
    pub name: String,
    pub ra: Option<String>,
    pub year: String,
    pub school: String,
    pub class_name: String,
    /// Número de matrículas (blocos) do aluno na turma.
    pub blocks: usize,
    pub subjects: Vec<SubjectRecord>,
    /// Página (1-based) onde o aluno começa.
    pub page: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Boletim {
    pub students: Vec<BoletimStudent>,
    /// Observações para mostrar ao usuário após a importação.
    pub warnings: Vec<String>,
}

pub fn parse_pdf(bytes: &[u8]) -> Result<Boletim, ImportError> {
    // A biblioteca de PDF pode entrar em pânico com arquivos malformados.
    let pages = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes))
        .map_err(|_| ImportError::Pdf("arquivo corrompido ou em formato não suportado".into()))?
        .map_err(|e| ImportError::Pdf(e.to_string()))?;
    parse_pages(&pages)
}

pub fn parse_pages<S: AsRef<str>>(pages: &[S]) -> Result<Boletim, ImportError> {
    let mut out = Boletim::default();
    let mut unrecognized = Vec::new();

    for (i, page) in pages.iter().enumerate() {
        let page = page.as_ref();
        let parsed = parse_page(page);
        match (header(page), parsed) {
            (Some(h), Some((blocks, subjects))) => {
                let student = BoletimStudent {
                    name: h.name,
                    ra: h.ra,
                    year: h.year,
                    school: h.school,
                    class_name: h.class_name,
                    blocks,
                    subjects,
                    page: i + 1,
                };
                // O mesmo aluno em outra página (ex.: boletim que continua).
                match out
                    .students
                    .iter_mut()
                    .find(|s| s.ra.is_some() && s.ra == student.ra)
                {
                    Some(existing) => merge_student(existing, student),
                    None => out.students.push(student),
                }
            }
            // Página sem cabeçalho, mas com tabela: continuação do aluno anterior.
            (None, Some((_, subjects))) if !out.students.is_empty() => {
                let last = out.students.last_mut().expect("checado acima");
                for s in subjects {
                    merge_subject(&mut last.subjects, s);
                }
            }
            _ if page.trim().is_empty() => {}
            _ => unrecognized.push(i + 1),
        }
    }

    if out.students.is_empty() {
        return Err(ImportError::Format {
            expected: "Boletim Escolar",
            detail: "nenhum aluno encontrado no PDF".into(),
        });
    }

    if !unrecognized.is_empty() {
        out.warnings.push(format!(
            "Páginas não reconhecidas (ignoradas): {}.",
            join_numbers(&unrecognized)
        ));
    }
    for s in &out.students {
        if s.blocks > 1 {
            out.warnings.push(format!(
                "{}: {} matrículas na turma no boletim; as notas e faltas foram combinadas.",
                s.name, s.blocks
            ));
        }
    }
    let mut concept_subjects: Vec<&str> = Vec::new();
    for s in &out.students {
        for subj in &s.subjects {
            let has_concept = subj
                .periods
                .iter()
                .any(|p| matches!(p.grade, Grade::Concept(_)));
            if has_concept && !concept_subjects.contains(&subj.name.as_str()) {
                concept_subjects.push(&subj.name);
            }
        }
    }
    if !concept_subjects.is_empty() {
        out.warnings.push(format!(
            "Notas em menção (ET, ES, AT...) não entram na média: {}.",
            concept_subjects.join(", ")
        ));
    }
    Ok(out)
}

struct Header {
    name: String,
    ra: Option<String>,
    year: String,
    school: String,
    class_name: String,
}

fn header(page: &str) -> Option<Header> {
    let text = clean(page);
    let name = between(&text, "Nome do Aluno:", &["RA:", "Ano Letivo:"])?;
    if name.is_empty() {
        return None;
    }
    let ra = between(&text, "RA:", &["Ano Letivo:"])
        .map(|r| r.replace(' ', ""))
        .filter(|r| !r.is_empty());
    let year = between(&text, "Ano Letivo:", &[])
        .and_then(|y| y.split_whitespace().next().map(str::to_owned))
        .unwrap_or_default();
    let school = between(&text, "Escola:", &["Tipo de Ensino:", "Turma:"]).unwrap_or_default();
    let class_name = between(&text, "Turma:", &["Disciplina", "Diretoria:"]).unwrap_or_default();
    Some(Header {
        name,
        ra,
        year,
        school,
        class_name,
    })
}

/// Texto entre `label` e o primeiro dos `ends` que aparecer depois dele.
fn between(text: &str, label: &str, ends: &[&str]) -> Option<String> {
    let start = text.find(label)? + label.len();
    let rest = &text[start..];
    let end = ends
        .iter()
        .filter_map(|e| rest.find(e))
        .min()
        .unwrap_or(rest.len());
    Some(rest[..end].trim().to_owned())
}

/// Lê as tabelas da página. Devolve (número de blocos, disciplinas).
fn parse_page(page: &str) -> Option<(usize, Vec<SubjectRecord>)> {
    let mut subjects: Vec<SubjectRecord> = Vec::new();
    let mut blocks = 0;
    let mut in_table = false;
    let mut prefix = String::new();

    for line in page.lines() {
        let t = line.trim();
        if t.starts_with("N F %Freq") {
            in_table = true;
            blocks += 1;
            prefix.clear();
            continue;
        }
        if t.starts_with("Siglas") || t.starts_with("Diretoria:") || t.starts_with("Disciplina ") {
            in_table = false;
            continue;
        }
        if !in_table || t.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = t.split_whitespace().collect();
        let row = (tokens.len() >= VALUES_PER_ROW)
            .then(|| parse_values(&tokens[tokens.len() - VALUES_PER_ROW..]))
            .flatten();
        match row {
            Some((periods, final_grade)) => {
                let head = tokens[..tokens.len() - VALUES_PER_ROW].join(" ");
                let name = clean(&format!("{prefix} {head}"));
                prefix.clear();
                if name.is_empty() {
                    continue;
                }
                merge_subject(
                    &mut subjects,
                    SubjectRecord {
                        name,
                        periods,
                        final_grade,
                    },
                );
            }
            // Parte de um nome de disciplina que quebrou de linha.
            None => {
                prefix.push(' ');
                prefix.push_str(t);
            }
        }
    }
    (!subjects.is_empty()).then_some((blocks.max(1), subjects))
}

fn parse_values(tokens: &[&str]) -> Option<(Vec<PeriodRecord>, Grade)> {
    let mut groups = Vec::with_capacity(GROUPS);
    for g in tokens.chunks(4) {
        groups.push(PeriodRecord {
            grade: parse_grade(g[0])?,
            absences: parse_count(g[1])?,
            attendance_pct: parse_pct(g[2])?,
            compensated: parse_count(g[3])?,
        });
    }
    let final_grade = groups.pop()?.grade;
    Some((groups, final_grade))
}

/// Junta uma disciplina na lista: se já existir (outro bloco), combina os
/// bimestres.
fn merge_subject(subjects: &mut Vec<SubjectRecord>, new: SubjectRecord) {
    let Some(existing) = subjects.iter_mut().find(|s| key(&s.name) == key(&new.name)) else {
        subjects.push(new);
        return;
    };
    for (old, new) in existing.periods.iter_mut().zip(new.periods) {
        if !new.has_data() {
            continue;
        }
        if !old.has_data() {
            *old = new;
            continue;
        }
        // Os dois blocos têm dados no mesmo bimestre: soma as faltas e fica
        // com a nota mais recente. A % deixa de valer (aulas diferentes).
        let grade = if new.grade.is_missing() {
            old.grade.clone()
        } else {
            new.grade
        };
        *old = PeriodRecord {
            grade,
            absences: sum(old.absences, new.absences),
            attendance_pct: None,
            compensated: sum(old.compensated, new.compensated),
        };
    }
    if !new.final_grade.is_missing() {
        existing.final_grade = new.final_grade;
    }
}

fn merge_student(existing: &mut BoletimStudent, other: BoletimStudent) {
    existing.blocks += other.blocks;
    for s in other.subjects {
        merge_subject(&mut existing.subjects, s);
    }
}

fn sum(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

fn join_numbers(n: &[usize]) -> String {
    n.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "Disciplina 1º Bimestre 2º Bimestre 3º Bimestre 4º Bimestre CF\n\
        N F %Freq AC N F %Freq AC N F %Freq AC N F %Freq AC N F %Freq AC\n";

    fn page(name: &str, ra: &str, body: &str) -> String {
        format!(
            "\n\nGOVERNO DO ESTADO DE SÃO PAULO\n\nSECRETARIA DE ESTADO DA EDUCAÇÃO\n\nBoletim Escolar\n\n\
             Nome do Aluno: {name} RA: {ra} /SP Ano Letivo: 2026\n\n\
             Diretoria: CIDADE EXEMPLO Escola: 99999 - ESCOLA ESTADUAL EXEMPLO\n\n\
             Tipo de Ensino: NOVO ENSINO MÉDIO Turma: 3ª SERIE A NOITE ANUAL\n\n{HEADER}\n{body}\n\
             Siglas   Resultado Final\n\nCF – Conselho Final \n(Quinto Conceito) N - Notas F - Faltas\n"
        )
    }

    const BODY: &str = "BIOLOGIA 8 2 90% - 6 - 100% - 4 2 91% - - - - - - 4 94% -\n\n\
        LINGUA PORTUGUESA 8 - 100% - 8 1 98% - 6 - 100% 1 - - - - - 1 99% -\n\n\
        ORIENTAÇÃO DE ESTUDO – LÍNGUA \n\
        PORTUGUESA 7 - 100% - 7 2 90% - 8 - 100% - - - - - - 2 97% -\n\n\
        PROJETO DE VIDA ET - 100% - ES - 100% - - - - - - - - - - - - -\n";

    #[test]
    fn parses_header_and_rows() {
        let b = parse_pages(&[page("ALUNA FICTICIA UM", "000000000001-1", BODY)]).unwrap();
        assert_eq!(b.students.len(), 1);
        let s = &b.students[0];
        assert_eq!(s.name, "ALUNA FICTICIA UM");
        assert_eq!(s.ra.as_deref(), Some("000000000001-1/SP"));
        assert_eq!(s.year, "2026");
        assert_eq!(s.school, "99999 - ESCOLA ESTADUAL EXEMPLO");
        assert_eq!(s.class_name, "3ª SERIE A NOITE ANUAL");
        assert_eq!(s.blocks, 1);

        let names: Vec<_> = s.subjects.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "BIOLOGIA",
                "LINGUA PORTUGUESA",
                "ORIENTAÇÃO DE ESTUDO – LÍNGUA PORTUGUESA",
                "PROJETO DE VIDA"
            ]
        );

        let bio = &s.subjects[0].periods;
        assert_eq!(bio[0].grade, Grade::Score(8.0));
        assert_eq!(bio[0].absences, Some(2));
        assert_eq!(bio[0].attendance_pct, Some(90));
        assert_eq!(bio[1].absences, None);
        assert_eq!(bio[2].grade, Grade::Score(4.0));
        assert!(!bio[3].has_data());

        // Ausência compensada no 3º bimestre de Português.
        assert_eq!(s.subjects[1].periods[2].compensated, Some(1));
        assert_eq!(s.subjects[3].periods[0].grade, Grade::Concept("ET".into()));
        assert!(b.warnings.iter().any(|w| w.contains("PROJETO DE VIDA")));
    }

    #[test]
    fn combines_two_enrollments_on_one_page() {
        let first = "BIOLOGIA - 15 29% - - - - - - - - - - - - - - 15 29% -\n";
        let second = "BIOLOGIA - - - - 3 4 79% - - 8 64% - - - - - - 12 72% -\n";
        let text = page("ALUNO FICTICIO DOIS", "000000000002-2", first).replace(
            "Siglas",
            &format!(
                "Diretoria: CIDADE EXEMPLO Escola: 99999 - ESCOLA ESTADUAL EXEMPLO\n\
                 Tipo de Ensino: NOVO ENSINO MÉDIO Turma: 3ª SERIE A NOITE ANUAL\n{HEADER}{second}\nSiglas"
            ),
        );
        let b = parse_pages(&[text]).unwrap();
        let s = &b.students[0];
        assert_eq!(s.blocks, 2);
        assert_eq!(s.subjects.len(), 1);
        let p = &s.subjects[0].periods;
        assert_eq!((p[0].absences, p[0].attendance_pct), (Some(15), Some(29)));
        assert_eq!((p[1].grade.score(), p[1].absences), (Some(3.0), Some(4)));
        assert_eq!(
            (p[2].grade.clone(), p[2].absences),
            (Grade::Missing, Some(8))
        );
        assert!(b.warnings.iter().any(|w| w.contains("2 matrículas")));
    }

    #[test]
    fn same_period_in_two_blocks_sums_absences() {
        let mut subjects = Vec::new();
        let rec = |grade, f| SubjectRecord {
            name: "FISICA".into(),
            periods: vec![
                PeriodRecord {
                    grade,
                    absences: Some(f),
                    attendance_pct: Some(90),
                    compensated: None,
                },
                PeriodRecord::empty(),
                PeriodRecord::empty(),
                PeriodRecord::empty(),
            ],
            final_grade: Grade::Missing,
        };
        merge_subject(&mut subjects, rec(Grade::Score(5.0), 2));
        merge_subject(&mut subjects, rec(Grade::Missing, 3));
        let p = &subjects[0].periods[0];
        assert_eq!(
            (p.grade.clone(), p.absences, p.attendance_pct),
            (Grade::Score(5.0), Some(5), None)
        );
    }

    #[test]
    fn many_pages_and_garbage() {
        let pages = vec![
            page("ALUNA UM", "1", BODY),
            String::new(),
            "uma página qualquer".to_owned(),
            page("ALUNO DOIS", "2", BODY),
        ];
        let b = parse_pages(&pages).unwrap();
        assert_eq!(b.students.len(), 2);
        assert_eq!(b.students[1].page, 4);
        assert!(b
            .warnings
            .iter()
            .any(|w| w.contains("Páginas não reconhecidas (ignoradas): 3.")));
    }

    #[test]
    fn rejects_unrelated_pdf_text() {
        assert!(matches!(
            parse_pages(&["Relatório financeiro\nTotal 123"]),
            Err(ImportError::Format { .. })
        ));
    }

    #[test]
    fn effective_absences_discounts_compensated() {
        let p = PeriodRecord {
            grade: Grade::Missing,
            absences: Some(5),
            attendance_pct: None,
            compensated: Some(2),
        };
        assert_eq!(p.effective_absences(), 3);
    }
}
