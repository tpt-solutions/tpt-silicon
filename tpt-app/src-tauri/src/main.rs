#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tpt_app_lib::commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            // File I/O
            commands::file_io::read_file,
            commands::file_io::write_file,
            commands::file_io::get_file_language,
            commands::file_io::list_directory,
            // Project management
            commands::project::open_folder,
            commands::project::scan_directory,
            commands::project::get_recent_projects,
            commands::project::save_recent_project,
            // Build pipeline
            commands::build::run_lint,
            commands::build::run_silica_parse,
            commands::build::run_silica_check,
            commands::build::run_silica_build,
            commands::build::run_tpt_sim,
            commands::build::run_tpt_drc,
            commands::build::run_full_build,
            commands::build::cancel_build,
            // Simulation
            commands::simulation::parse_vcd_signals,
            commands::simulation::read_vcd_values,
            commands::simulation::read_vcd_time_range,
            commands::simulation::load_tptir_info,
            // Layout
            commands::layout::load_layout,
            commands::layout::run_drc_check,
            commands::layout::get_cell_library,
            // Tool detection
            commands::tools::check_tools,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
