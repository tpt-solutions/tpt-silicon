use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::command;

#[derive(Serialize, Deserialize, Clone)]
pub struct ProjectFile {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub extension: Option<String>,
    pub children: Option<Vec<ProjectFile>>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ProjectInfo {
    pub root: String,
    pub name: String,
    pub silica_files: Vec<String>,
    pub verilog_files: Vec<String>,
    pub has_manifest: bool,
}

#[command]
pub fn open_folder(path: String) -> Result<ProjectInfo, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("{} is not a directory", path));
    }
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "untitled".to_string());

    let mut silica_files = Vec::new();
    let mut verilog_files = Vec::new();
    let mut has_manifest = false;

    collect_files(&root, &root, &mut silica_files, &mut verilog_files, &mut has_manifest)?;

    Ok(ProjectInfo {
        root: path,
        name,
        silica_files,
        verilog_files,
        has_manifest,
    })
}

fn collect_files(
    dir: &Path,
    root: &Path,
    silica: &mut Vec<String>,
    verilog: &mut Vec<String>,
    has_manifest: &mut bool,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(&path);
        let rel_str = rel.to_string_lossy().to_string();

        if path.is_dir() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name == "target" || name == "node_modules" || name == ".git" {
                continue;
            }
            collect_files(&path, root, silica, verilog, has_manifest)?;
        } else {
            match path.extension().and_then(|e| e.to_str()) {
                Some("silica") => silica.push(rel_str),
                Some("v" | "sv" | "svh") => verilog.push(rel_str),
                Some("toml") if path.file_name().map_or(false, |n| n == "Silica.toml") => {
                    *has_manifest = true;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[command]
pub fn scan_directory(path: String) -> Result<Vec<ProjectFile>, String> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("{} is not a directory", path));
    }
    scan_dir_inner(&dir)
}

fn scan_dir_inner(dir: &Path) -> Result<Vec<ProjectFile>, String> {
    let mut entries: Vec<ProjectFile> = Vec::new();
    let read = std::fs::read_dir(dir).map_err(|e| e.to_string())?;

    for entry in read.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();

        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }

        if path.is_dir() {
            let children = scan_dir_inner(&path)?;
            entries.push(ProjectFile {
                name,
                path: path.to_string_lossy().to_string(),
                is_dir: true,
                extension: None,
                children: Some(children),
            });
        } else {
            let ext = path.extension().and_then(|e| e.to_str()).map(|s| s.to_string());
            entries.push(ProjectFile {
                name,
                path: path.to_string_lossy().to_string(),
                is_dir: false,
                extension: ext,
                children: None,
            });
        }
    }

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
    Ok(entries)
}

#[command]
pub fn get_recent_projects() -> Result<Vec<String>, String> {
    let config_dir = dirs::config_dir()
        .ok_or_else(|| "cannot determine config directory".to_string())?
        .join("tpt-silicon-ide");

    let recents_path = config_dir.join("recent_projects.json");
    if !recents_path.exists() {
        return Ok(Vec::new());
    }
    let data = std::fs::read_to_string(&recents_path).map_err(|e| e.to_string())?;
    let projects: Vec<String> = serde_json::from_str(&data).map_err(|e| e.to_string())?;
    Ok(projects)
}

#[command]
pub fn save_recent_project(path: String) -> Result<(), String> {
    let config_dir = dirs::config_dir()
        .ok_or_else(|| "cannot determine config directory".to_string())?
        .join("tpt-silicon-ide");

    std::fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;

    let recents_path = config_dir.join("recent_projects.json");
    let mut projects: Vec<String> = if recents_path.exists() {
        let data = std::fs::read_to_string(&recents_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        Vec::new()
    };

    projects.retain(|p| p != &path);
    projects.insert(0, path);
    projects.truncate(10);

    let data = serde_json::to_string_pretty(&projects).map_err(|e| e.to_string())?;
    std::fs::write(&recents_path, data).map_err(|e| e.to_string())?;
    Ok(())
}
