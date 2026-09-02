#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::Manager;
use tpt_silicon_app_lib::commands;
use tpt_silicon_app_lib::commands::build::AppState;
use tpt_silicon_app_lib::lsp::LspManager;

#[tauri::command]
fn lsp_send(manager: tauri::State<'_, LspManager>, message: String) -> Result<(), String> {
    manager.send(message)
}

fn main() {
    let cancel = Arc::new(AtomicBool::new(false));

    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState { cancel: Arc::clone(&cancel) })
        .setup(move |app| {
            let state_arc = Arc::new(AppState { cancel });
            let manager = LspManager::spawn(app.handle().clone(), state_arc);
            app.manage(manager);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::file_io::read_file,
            commands::file_io::write_file,
            commands::file_io::get_file_language,
            commands::file_io::list_directory,
            commands::project::open_folder,
            commands::project::scan_directory,
            commands::project::get_recent_projects,
            commands::project::save_recent_project,
            commands::build::run_lint,
            commands::build::run_tpt_silica_parse,
            commands::build::run_silica_check,
            commands::build::run_silica_build,
            commands::build::run_tpt_sim,
            commands::build::run_tpt_drc,
            commands::build::run_full_build,
            commands::build::cancel_build,
            commands::simulation::parse_vcd_signals,
            commands::simulation::read_vcd_values,
            commands::simulation::read_vcd_time_range,
            commands::simulation::load_tptir_info,
            commands::layout::load_layout,
            commands::layout::run_drc_check,
            commands::layout::get_cell_library,
            commands::sipi::solve_thermal,
            commands::sipi::solve_impedance,
            commands::smp::get_fab_capabilities,
            commands::smp::export_smp,
            commands::smp::predict_yield_heatmap,
            commands::tools::check_tools,
            lsp_send,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
