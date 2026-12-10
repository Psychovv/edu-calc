mod commands;
mod db;
mod error;

use std::sync::Mutex;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = db::Db::open(&dir.join("educalc.db"))?;
            app.manage(Mutex::new(db));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_rules,
            commands::set_rules,
            commands::list_subjects,
            commands::create_subject,
            commands::update_subject,
            commands::delete_subject,
            commands::get_gradebook,
            commands::add_student,
            commands::rename_student,
            commands::remove_student,
            commands::add_assessment,
            commands::update_assessment,
            commands::delete_assessment,
            commands::set_grade,
            commands::set_absences,
            commands::set_resit,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o EduCalc");
}
