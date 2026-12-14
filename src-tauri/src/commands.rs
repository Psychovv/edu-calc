//! Comandos chamados pela interface via `invoke`. Mantenha-os finos: validação
//! e regras ficam em `db` e no `edu-core`.

use std::sync::Mutex;

use std::path::PathBuf;

use edu_core::model::{
    Assessment, AssessmentInput, ClassPanel, CouncilDecision, Gradebook, Id, ImportReport,
    SchoolClass, Student, Subject, SubjectInput,
};
use edu_core::GradingRules;
use tauri::State;

use crate::db::Db;
use crate::error::{AppError, AppResult};

pub type DbState = Mutex<Db>;

fn with_db<T>(state: &State<DbState>, f: impl FnOnce(&mut Db) -> AppResult<T>) -> AppResult<T> {
    // Um painel travado por panic não deve impedir o uso do resto do app.
    let mut db = state.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut db)
}

#[tauri::command]
pub fn get_rules(state: State<DbState>) -> AppResult<GradingRules> {
    with_db(&state, |db| db.rules())
}

#[tauri::command]
pub fn set_rules(state: State<DbState>, rules: GradingRules) -> AppResult<()> {
    with_db(&state, |db| db.set_rules(&rules))
}

#[tauri::command]
pub fn list_subjects(state: State<DbState>) -> AppResult<Vec<Subject>> {
    with_db(&state, |db| db.subjects())
}

#[tauri::command]
pub fn create_subject(state: State<DbState>, input: SubjectInput) -> AppResult<Subject> {
    with_db(&state, |db| db.create_subject(&input))
}

#[tauri::command]
pub fn update_subject(state: State<DbState>, id: Id, input: SubjectInput) -> AppResult<Subject> {
    with_db(&state, |db| db.update_subject(id, &input))
}

#[tauri::command]
pub fn delete_subject(state: State<DbState>, id: Id) -> AppResult<()> {
    with_db(&state, |db| db.delete_subject(id))
}

#[tauri::command]
pub fn get_gradebook(state: State<DbState>, subject_id: Id) -> AppResult<Gradebook> {
    with_db(&state, |db| db.gradebook(subject_id))
}

#[tauri::command]
pub fn add_student(state: State<DbState>, subject_id: Id, name: String) -> AppResult<Student> {
    with_db(&state, |db| db.add_student(subject_id, &name))
}

#[tauri::command]
pub fn rename_student(state: State<DbState>, id: Id, name: String) -> AppResult<()> {
    with_db(&state, |db| db.rename_student(id, &name))
}

#[tauri::command]
pub fn remove_student(state: State<DbState>, subject_id: Id, student_id: Id) -> AppResult<()> {
    with_db(&state, |db| db.remove_student(subject_id, student_id))
}

#[tauri::command]
pub fn add_assessment(
    state: State<DbState>,
    subject_id: Id,
    input: AssessmentInput,
) -> AppResult<Assessment> {
    with_db(&state, |db| db.add_assessment(subject_id, &input))
}

#[tauri::command]
pub fn update_assessment(state: State<DbState>, id: Id, input: AssessmentInput) -> AppResult<()> {
    with_db(&state, |db| db.update_assessment(id, &input))
}

#[tauri::command]
pub fn delete_assessment(state: State<DbState>, id: Id) -> AppResult<()> {
    with_db(&state, |db| db.delete_assessment(id))
}

#[tauri::command]
pub fn set_grade(
    state: State<DbState>,
    assessment_id: Id,
    student_id: Id,
    score: Option<f64>,
) -> AppResult<()> {
    with_db(&state, |db| db.set_grade(assessment_id, student_id, score))
}

#[tauri::command]
pub fn set_absences(
    state: State<DbState>,
    subject_id: Id,
    student_id: Id,
    absences: u32,
) -> AppResult<()> {
    with_db(&state, |db| {
        db.set_absences(subject_id, student_id, absences)
    })
}

#[tauri::command]
pub fn set_resit(
    state: State<DbState>,
    subject_id: Id,
    student_id: Id,
    score: Option<f64>,
) -> AppResult<()> {
    with_db(&state, |db| db.set_resit(subject_id, student_id, score))
}

#[tauri::command]
pub fn list_classes(state: State<DbState>) -> AppResult<Vec<SchoolClass>> {
    with_db(&state, |db| db.classes())
}

#[tauri::command]
pub fn get_class_panel(state: State<DbState>, class_id: Id) -> AppResult<ClassPanel> {
    with_db(&state, |db| db.class_panel(class_id))
}

#[tauri::command]
pub fn set_decision(
    state: State<DbState>,
    class_id: Id,
    student_id: Id,
    decision: Option<CouncilDecision>,
) -> AppResult<()> {
    with_db(&state, |db| db.set_decision(class_id, student_id, decision))
}

#[tauri::command]
pub fn delete_class(state: State<DbState>, id: Id) -> AppResult<()> {
    with_db(&state, |db| db.delete_class(id))
}

/// Arquivo lido e interpretado, ainda não gravado.
enum Parsed {
    Boletim(edu_import::boletim::Boletim),
    Mapao(edu_import::mapao::Mapao),
}

fn parse_file(path: &PathBuf) -> AppResult<Parsed> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bytes = std::fs::read(path)?;
    match ext.as_str() {
        "pdf" => Ok(Parsed::Boletim(edu_import::boletim::parse_pdf(&bytes)?)),
        "xlsx" => Ok(Parsed::Mapao(edu_import::mapao::parse_xlsx(&bytes)?)),
        _ => Err(AppError::invalid(
            "Formato não suportado. Use o boletim em PDF ou o mapão em Excel (.xlsx).",
        )),
    }
}

/// Importa boletins (PDF) e mapões (xlsx). A leitura dos arquivos acontece
/// fora da trava do banco; a gravação de cada arquivo é uma transação.
#[tauri::command]
pub async fn import_files(
    state: State<'_, DbState>,
    paths: Vec<PathBuf>,
) -> AppResult<Vec<ImportReport>> {
    let mut reports = Vec::new();
    // Boletins antes dos mapões: o mapão completa (situação, frequência oficial).
    let mut parsed = Vec::with_capacity(paths.len());
    for path in &paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let file = parse_file(path).map_err(|e| AppError::invalid(format!("{name}: {e}")))?;
        parsed.push(file);
    }
    parsed.sort_by_key(|p| matches!(p, Parsed::Mapao(_)));
    for file in parsed {
        match file {
            Parsed::Boletim(b) => reports.extend(with_db(&state, |db| db.import_boletim(&b))?),
            Parsed::Mapao(m) => reports.push(with_db(&state, |db| db.import_mapao(&m))?),
        }
    }
    Ok(reports)
}
