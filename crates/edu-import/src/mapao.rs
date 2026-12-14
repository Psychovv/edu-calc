//! Mapão (xlsx da SED-SP): "Registro e Controle do Rendimento Escolar".
//!
//! Layout: metadados nas primeiras linhas (rótulo na coluna A, valor na B),
//! depois uma linha de cabeçalho com "ALUNO", "SITUAÇÃO" e um grupo de 4
//! colunas por disciplina (Nº, M, F, AC) mais o grupo TOTAL (TF, Fre(%),
//! FT An, Fre An(%)). Uma linha por aluno, seguida de "Aulas Dadas: N" por
//! disciplina e a legenda.

use std::io::Cursor;

use calamine::{open_workbook_from_rs, Data, Range, Reader, Xlsx};

use crate::normalize::{clean, key};
use crate::{parse_count, parse_grade, parse_pct, Grade, ImportError};

#[derive(Debug, Clone, PartialEq)]
pub struct MapaoSubject {
    pub name: String,
    /// Código da disciplina na SED (segunda linha do cabeçalho).
    pub code: Option<String>,
    /// Aulas dadas no bimestre.
    pub classes_given: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapaoEntry {
    pub grade: Grade,
    pub absences: Option<u32>,
    pub compensated: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapaoStudent {
    /// Número de chamada (coluna "Nº").
    pub number: Option<u32>,
    pub name: String,
    /// Situação na SED: Ativo, Transferido, Remanejamento...
    pub status: String,
    /// Uma entrada por disciplina, na ordem de `Mapao::subjects`.
    pub entries: Vec<MapaoEntry>,
    pub annual_absences: Option<u32>,
    /// Frequência anual entre 0 e 1.
    pub annual_attendance: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mapao {
    pub year: String,
    pub school: String,
    pub class_name: String,
    /// "Tipo Fechamento" (ex.: "Conselho Quarto Bimestre").
    pub closing: String,
    /// Bimestre (1–4) a que as notas se referem; `None` se não identificado.
    pub period: Option<usize>,
    pub subjects: Vec<MapaoSubject>,
    pub students: Vec<MapaoStudent>,
}

pub fn parse_xlsx(bytes: &[u8]) -> Result<Mapao, ImportError> {
    let mut wb: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes))
        .map_err(|e: calamine::XlsxError| ImportError::Spreadsheet(e.to_string()))?;
    let range = wb
        .worksheet_range_at(0)
        .ok_or_else(|| ImportError::Spreadsheet("a planilha está vazia".into()))?
        .map_err(|e| ImportError::Spreadsheet(e.to_string()))?;
    parse_grid(&grid(&range))
}

fn grid(range: &Range<Data>) -> Vec<Vec<String>> {
    range
        .rows()
        .map(|r| r.iter().map(cell_text).collect())
        .collect()
}

fn cell_text(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_owned(),
        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
        Data::Float(f) => f.to_string(),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

fn format_err(detail: &str) -> ImportError {
    ImportError::Format {
        expected: "mapão",
        detail: detail.to_owned(),
    }
}

/// Interpreta a planilha já convertida em texto (linhas × colunas).
pub fn parse_grid(rows: &[Vec<String>]) -> Result<Mapao, ImportError> {
    let at = |r: usize, c: usize| {
        rows.get(r)
            .and_then(|row| row.get(c))
            .map_or("", String::as_str)
    };

    let header = (0..rows.len())
        .find(|&r| key(at(r, 0)) == "ALUNO")
        .ok_or_else(|| format_err("cabeçalho com a coluna ALUNO não encontrado"))?;
    let sub = header + 1;

    // Metadados: "Rótulo:" na coluna A, valor na B.
    let meta = |label: &str| -> String {
        (0..header)
            .find(|&r| key(at(r, 0)).trim_end_matches(':') == label)
            .map(|r| clean(at(r, 1)))
            .unwrap_or_default()
    };

    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let label_col = |start: usize, label: &str| -> Option<usize> {
        (start..(start + 4).min(width)).find(|&c| key(at(sub, c)) == label)
    };

    struct Group {
        m: usize,
        f: Option<usize>,
        ac: Option<usize>,
        start: usize,
    }
    let mut subjects = Vec::new();
    let mut groups = Vec::new();
    let mut total_start = None;
    for c in 2..width {
        let title = at(header, c);
        if title.is_empty() {
            continue;
        }
        if key(title) == "TOTAL" {
            total_start = Some(c);
            continue;
        }
        let mut lines = title.lines().map(str::trim).filter(|l| !l.is_empty());
        let name = clean(lines.next().unwrap_or_default());
        let code = lines.next().map(str::to_owned);
        let Some(m) = label_col(c, "M") else {
            return Err(format_err(&format!(
                "coluna M (menção) não encontrada para {name}"
            )));
        };
        groups.push(Group {
            m,
            f: label_col(c, "F"),
            ac: label_col(c, "AC"),
            start: c,
        });
        subjects.push(MapaoSubject {
            name,
            code,
            classes_given: None,
        });
    }
    if subjects.is_empty() {
        return Err(format_err("nenhuma disciplina no cabeçalho"));
    }
    let number_col = groups.first().and_then(|g| label_col(g.start, "NO"));
    let ft_an = total_start.and_then(|t| label_col(t, "FT AN"));
    let fre_an = total_start.and_then(|t| label_col(t, "FRE AN(%)"));

    let mut students = Vec::new();
    for r in sub + 1..rows.len() {
        let name = clean(at(r, 0));
        // Linha "Aulas Dadas: N" (coluna A vazia) ou fim da tabela.
        if name.is_empty() {
            for (g, s) in groups.iter().zip(subjects.iter_mut()) {
                if let Some(n) = at(r, g.start).strip_prefix("Aulas Dadas:") {
                    s.classes_given = n.trim().parse().ok();
                }
            }
            continue;
        }
        if key(&name) == "LEGENDA" {
            break;
        }
        if at(r, 1).is_empty() {
            continue;
        }
        let entries = groups
            .iter()
            .map(|g| MapaoEntry {
                grade: parse_grade(at(r, g.m)).unwrap_or(Grade::Missing),
                absences: g.f.and_then(|c| parse_count(at(r, c)).flatten()),
                compensated: g.ac.and_then(|c| parse_count(at(r, c)).flatten()),
            })
            .collect();
        students.push(MapaoStudent {
            number: number_col.and_then(|c| at(r, c).parse().ok()),
            name,
            status: clean(at(r, 1)),
            entries,
            annual_absences: ft_an.and_then(|c| parse_count(at(r, c)).flatten()),
            annual_attendance: fre_an
                .and_then(|c| parse_pct(at(r, c)).flatten())
                .map(|p| f64::from(p) / 100.0),
        });
    }
    if students.is_empty() {
        return Err(format_err("nenhum aluno encontrado"));
    }

    let closing = meta("TIPO FECHAMENTO");
    Ok(Mapao {
        year: meta("ANO LETIVO"),
        school: meta("ESCOLA"),
        class_name: meta("TURMA"),
        period: period_of(&closing),
        closing,
        subjects,
        students,
    })
}

fn period_of(closing: &str) -> Option<usize> {
    let k = key(closing);
    [
        ("PRIMEIRO", 1),
        ("SEGUNDO", 2),
        ("TERCEIRO", 3),
        ("QUARTO", 4),
    ]
    .iter()
    .find(|(w, _)| k.contains(w))
    .map(|&(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_xlsxwriter::Workbook;

    /// Monta um mapão fictício com o mesmo layout do arquivo da SED.
    fn sample_xlsx() -> Vec<u8> {
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        let meta = [
            ("Ano Letivo:", "2026"),
            ("Diretoria:", "Cidade Exemplo"),
            ("Escola:", "Escola Estadual Exemplo"),
            ("Tipo de Ensino:", "14 - ENSINO FUNDAMENTAL DE 9 ANOS"),
            ("Turma:", "6º ANO A TARDE ANUAL"),
            ("Tipo Fechamento:", "Conselho Quarto Bimestre"),
            ("Total de Aulas Dadas:", "50"),
        ];
        ws.write(0, 0, "Registro e Controle do Rendimento Escolar")
            .unwrap();
        for (i, (k, v)) in meta.iter().enumerate() {
            ws.write(1 + i as u32, 0, *k).unwrap();
            ws.write(1 + i as u32, 1, *v).unwrap();
        }
        let h = 10;
        ws.write(h, 0, "ALUNO").unwrap();
        ws.write(h, 1, "SITUAÇÃO").unwrap();
        let subjects = [
            "ARTE\n1813",
            "LINGUA PORTUGUESA\n1100",
            "PROJETO DE VIDA\n8441",
        ];
        for (i, s) in subjects.iter().enumerate() {
            let c = 2 + 4 * i as u16;
            ws.write(h, c, *s).unwrap();
            for (j, l) in ["Nº", "M", "F", "AC"].iter().enumerate() {
                ws.write(h + 1, c + j as u16, *l).unwrap();
            }
        }
        ws.write(h, 14, "TOTAL").unwrap();
        for (j, l) in ["TF", "Fre(%)", "FT An", "Fre An(%)"].iter().enumerate() {
            ws.write(h + 1, 14 + j as u16, *l).unwrap();
        }
        let rows: [(&str, &str, [&str; 9], [&str; 4]); 3] = [
            (
                "ALUNA FICTICIA UM",
                "Ativo",
                ["8", "0", "0", "6", "2", "1", "-", "-", "-"],
                ["2", "96%", "10", "97%"],
            ),
            (
                "ALUNO FICTICIO DOIS",
                "Transferido",
                ["-", "0", "0", "-", "0", "0", "-", "-", "-"],
                ["0", "100%", "3", "99%"],
            ),
            (
                "ALUNA FICTICIA TRES",
                "Ativo",
                ["4", "5", "0", "3", "12", "2", "-", "-", "-"],
                ["15", "70%", "140", "72%"],
            ),
        ];
        for (i, (name, status, vals, total)) in rows.iter().enumerate() {
            let r = h + 2 + i as u32;
            ws.write(r, 0, *name).unwrap();
            ws.write(r, 1, *status).unwrap();
            for g in 0..3 {
                let c = 2 + 4 * g as u16;
                ws.write(r, c, (i + 1) as u32).unwrap();
                for k in 0..3 {
                    ws.write(r, c + 1 + k as u16, vals[g * 3 + k]).unwrap();
                }
            }
            for (j, v) in total.iter().enumerate() {
                if j == 0 || j == 2 {
                    ws.write(r, 14 + j as u16, v.parse::<u32>().unwrap())
                        .unwrap();
                } else {
                    ws.write(r, 14 + j as u16, *v).unwrap();
                }
            }
        }
        let r = h + 5;
        ws.write(r, 0, " ").unwrap();
        for (i, n) in [20, 32, 0].iter().enumerate() {
            ws.write(r, 2 + 4 * i as u16, format!("Aulas Dadas: {n}"))
                .unwrap();
        }
        ws.write(r + 2, 0, "Legenda").unwrap();
        ws.write(
            r + 3,
            0,
            "M - Menção (corresponde ao resultado informado no fechamento)",
        )
        .unwrap();
        wb.save_to_buffer().unwrap()
    }

    #[test]
    fn parses_sample_layout() {
        let m = parse_xlsx(&sample_xlsx()).unwrap();
        assert_eq!(m.year, "2026");
        assert_eq!(m.school, "Escola Estadual Exemplo");
        assert_eq!(m.class_name, "6º ANO A TARDE ANUAL");
        assert_eq!(m.period, Some(4));

        let names: Vec<_> = m.subjects.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["ARTE", "LINGUA PORTUGUESA", "PROJETO DE VIDA"]);
        assert_eq!(m.subjects[0].code.as_deref(), Some("1813"));
        assert_eq!(m.subjects[1].classes_given, Some(32));

        assert_eq!(m.students.len(), 3);
        let a = &m.students[0];
        assert_eq!(a.status, "Ativo");
        assert_eq!(a.entries[0].grade, Grade::Score(8.0));
        assert_eq!(
            (a.entries[1].absences, a.entries[1].compensated),
            (Some(2), Some(1))
        );
        assert_eq!(a.entries[2].grade, Grade::Missing);
        assert_eq!(a.annual_absences, Some(10));
        assert_eq!(a.annual_attendance, Some(0.97));
        assert_eq!(m.students[1].status, "Transferido");
        assert_eq!(m.students[2].annual_attendance, Some(0.72));
        assert_eq!(m.students[2].number, Some(3));
    }

    #[test]
    fn rejects_other_spreadsheets() {
        let mut wb = Workbook::new();
        wb.add_worksheet().write(0, 0, "Planilha qualquer").unwrap();
        let bytes = wb.save_to_buffer().unwrap();
        assert!(matches!(
            parse_xlsx(&bytes),
            Err(ImportError::Format { .. })
        ));
        assert!(matches!(
            parse_xlsx(b"nao e xlsx"),
            Err(ImportError::Spreadsheet(_))
        ));
    }

    #[test]
    fn closing_period() {
        assert_eq!(period_of("Conselho Quarto Bimestre"), Some(4));
        assert_eq!(period_of("Primeiro Bimestre"), Some(1));
        assert_eq!(period_of("Conselho Final"), None);
    }
}
