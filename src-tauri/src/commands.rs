//! Comandos chamados pela interface via `invoke`. Mantenha-os finos: validação
//! e regras ficam em `db` e no `edu-core`.

use std::sync::Mutex;

use edu_core::model::{Assessment, AssessmentInput, Gradebook, Id, Student, Subject, SubjectInput};
use edu_core::GradingRules;
use tauri::State;

use crate::db::Db;
use crate::error::AppResult;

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
