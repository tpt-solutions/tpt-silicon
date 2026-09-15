use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct FileContent {
    pub path: String,
    pub content: String,
    pub language: String,
}

#[tauri::command]
pub fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn write_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_file_language(path: String) -> String {
    std::path::Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|ext| match ext {
            "silica" => "silica",
            "v" | "sv" | "svh" => "verilog",
            "toml" => "toml",
            "md" => "markdown",
            _ => "plaintext",
        })
        .unwrap_or("plaintext")
        .to_string()
}

#[tauri::command]
pub fn list_directory(path: String) -> Result<Vec<String>, String> {
    std::fs::read_dir(&path)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .map_err(|e| e.to_string())
}
