# Phase 5: Desktop App / Unified IDE — Implementation Plan

**Status**: Draft
**Date**: 2026-07-08
**Scope**: Tauri v2 + React 18 + TypeScript desktop IDE integrating all TPT Silicon tools

---

## Architecture Decision: Project Structure

**Decision**: Create a new workspace member `tpt-app` rather than converting `tpt-silicon-wave` into the Tauri shell.

**Rationale**: Tauri v2 expects a specific `src-tauri/Cargo.toml` + frontend structure. Shoehorning this into `tpt-silicon-wave` would break the workspace convention where each crate is a focused tool library. Instead:

- `tpt-app/` — the Tauri desktop app (new workspace member)
  - `src-tauri/` — Rust backend binary + library (`lib.rs` = IPC commands)
  - `ui/` — React + TypeScript + Vite frontend
- `tpt-silicon-wave/` — waveform-specific backend logic (library crate, no binary)
  - Provides `WaveformSession`, VCD chunking, protocol decoder types
  - `tpt-app` depends on `tpt-silicon-wave` for waveform panel backend
- The `tpt-silicon-wave` crate stays in the workspace as a library consumed by `tpt-app`

This keeps every existing crate unchanged and follows Tauri v2 conventions.

---

## Sub-Phase Overview

| # | Name | Deliverable | Complexity | Depends On |
|---|------|------------|------------|------------|
| 5.1 | Tauri Shell | App window, dev server, hot reload | Small | — |
| 5.2 | Monaco Editor | Code editing, file open/save, Silica syntax | Medium | 5.1 |
| 5.3 | Build Dashboard | IPC commands for all tools, progress UI | Large | 5.1 |
| 5.4 | Lint Integration | Real-time diagnostics in Monaco from tpt-silicon-lint | Medium | 5.2, 5.3 |
| 5.5 | tpt-silicon-wave Panel | Waveform viewer (Canvas first, WebGPU later) | Large | 5.3 |
| 5.6 | Layout + DRC Panel | Layout visualization, DRC violation overlay | Large | 5.3 |
| 5.7 | Documentation Viewer | Render tpt-silicon-doc Markdown output | Small | 5.3 |
| 5.8 | Project Management | File watching, build config, project save/load | Medium | 5.1 |
| 5.9 | Packaging | Cross-platform installers (Win/Mac/Linux) | Medium | All above |

**Critical path**: 5.1 → 5.2 → 5.4 (get editor + lint working)
**Parallel track**: 5.3 can start alongside 5.2 (backend commands don't need UI)
**Can defer**: 5.5, 5.6, 5.7 (panels that add features incrementally)

---

## Sub-Phase 5.1: Tauri Shell Scaffold

**Goal**: Empty Tauri v2 app with React frontend, dev server, hot reload, Tailwind CSS.

### Files to Create

```
tpt-app/
├── Cargo.toml                          # Tauri binary + lib, workspace member
├── src-tauri/
│   ├── Cargo.toml                      # tauri deps, build deps
│   ├── tauri.conf.json                 # Tauri v2 config
│   ├── capabilities/
│   │   └── default.json                # Tauri v2 capability permissions
│   ├── build.rs                        # tauri_build::build()
│   └── src/
│       ├── main.rs                     # tauri::Builder::default().run()
│       ├── lib.rs                      # Tauri IPC commands (empty initially)
│       └── commands/
│           └── mod.rs                  # Module re-exports
├── ui/
│   ├── package.json                    # React 18, TypeScript, Vite, Tailwind
│   ├── tsconfig.json
│   ├── vite.config.ts                  # @tauri-apps/api integration
│   ├── tailwind.config.ts
│   ├── postcss.config.js
│   ├── index.html                      # Vite entry point
│   └── src/
│       ├── main.tsx                    # React root mount
│       ├── App.tsx                     # Root component (placeholder layout)
│       ├── styles/
│       │   └── globals.css             # Tailwind directives + base styles
│       └── components/
│           └── Placeholder.tsx          # "TPT Silicon IDE" welcome screen
└── README.md                           # Dev instructions
```

### Files to Modify

- `Cargo.toml` (workspace root): Add `"tpt-app"` to `[workspace] members`
- `tpt-silicon-wave/Cargo.toml`: Add dependencies on `tpt-silicon-ir`, `serde`, `serde_json` (prep for 5.5)

### Rust Backend (`tpt-silicon-app/src-tauri/src/main.rs`)

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

### React Frontend (`tpt-silicon-app/ui/src/App.tsx`)

```tsx
function App() {
  return (
    <div className="h-screen bg-gray-900 text-white flex flex-col">
      <header className="h-10 bg-gray-800 border-b border-gray-700 flex items-center px-4">
        <span className="font-semibold text-sm">TPT Silicon IDE</span>
      </header>
      <main className="flex-1 flex items-center justify-center">
        <Placeholder />
      </main>
    </div>
  );
}
```

### Key Configuration

**`tauri.conf.json`** (Tauri v2):
```json
{
  "$schema": "https://raw.githubusercontent.com/nicholasrice/tauri/dev/packages/api/schema.json",
  "productName": "TPT Silicon",
  "identifier": "com.tpt.silicon",
  "build": {
    "frontendDist": "../ui/dist",
    "devUrl": "http://localhost:5173",
    "beforeDevCommand": "cd ../ui && npm run dev",
    "beforeBuildCommand": "cd ../ui && npm run build"
  },
  "app": {
    "windows": [
      {
        "title": "TPT Silicon IDE",
        "width": 1400,
        "height": 900
      }
    ]
  }
}
```

**`tpt-app/Cargo.toml`**:
```toml
[package]
name = "tpt-silicon-app"
version.workspace = true
edition.workspace = true
license.workspace = true
description = "TPT Silicon unified desktop IDE"

[dependencies]
tauri = { version = "2", features = [] }
tauri-plugin-fs = "2"
tauri-plugin-dialog = "2"
tauri-plugin-shell = "2"
serde = { workspace = true }
serde_json = { workspace = true }

[build-dependencies]
tauri-build = { version = "2", features = [] }

[lints]
workspace = true
```

**`ui/package.json`**:
```json
{
  "name": "tpt-silicon-ui",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.0.0",
    "react": "^18.3.0",
    "react-dom": "^18.3.0"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2.0.0",
    "@types/react": "^18.3.0",
    "@types/react-dom": "^18.3.0",
    "@vitejs/plugin-react": "^4.3.0",
    "autoprefixer": "^10.4.0",
    "postcss": "^8.4.0",
    "tailwindcss": "^3.4.0",
    "typescript": "^5.5.0",
    "vite": "^6.0.0"
  }
}
```

### Verification

1. `cargo build -p tpt-silicon-app` compiles the Rust backend
2. `cd tpt-silicon-app/ui && npm install && npm run dev` starts the Vite dev server
3. `cargo tauri dev` (from `tpt-app/`) launches the desktop window
4. Window shows "TPT Silicon IDE" welcome screen
5. Hot reload works: edit `App.tsx`, see changes without restarting

---

## Sub-Phase 5.2: Monaco Editor Integration

**Goal**: Full Monaco editor with file open/save, Silica syntax highlighting, and basic editing features.

### Files to Create

```
tpt-silicon-app/ui/src/
├── components/
│   ├── Editor/
│   │   ├── EditorPanel.tsx            # Monaco editor wrapper
│   │   ├── EditorTabs.tsx             # Tab bar for multiple files
│   │   └── EditorToolbar.tsx          # Format, lint, save buttons
│   └── Layout/
│       └── PanelLayout.tsx            # Split-panel layout manager
├── hooks/
│   ├── useEditor.ts                   # Editor state management
│   └── useTauriCommand.ts             # Generic Tauri IPC hook
├── languages/
│   └── silica.ts                      # Monarch tokenizer for Silica syntax
├── stores/
│   └── editorStore.ts                 # File state, dirty flags, open files
└── types/
    └── editor.ts                      # FileDescriptor, EditorState types
```

### Files to Modify

- `tpt-silicon-app/ui/package.json`: Add `@monaco-editor/react` dependency
- `tpt-silicon-app/src-tauri/src/lib.rs`: Add file I/O IPC commands
- `tpt-silicon-app/src-tauri/Cargo.toml`: Add `tauri-plugin-fs` if not present

### Rust Backend Commands (`tpt-silicon-app/src-tauri/src/commands/file_io.rs`)

```rust
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct FileContent {
    pub path: String,
    pub content: String,
    pub language: String,  // "silica", "verilog", "toml"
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
pub fn get_file_extension(path: String) -> String {
    std::path::Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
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
```

### Silica Monarch Tokenizer (`tpt-silicon-app/ui/src/languages/silica.ts`)

This defines syntax highlighting for Silica files. Key token categories:

```typescript
import type * as Monaco from 'monaco-editor';

export const silicaLanguageDef: Monaco.languages.IMonarchLanguage = {
  defaultToken: '',
  keywords: ['module', 'endmodule', 'input', 'output', 'wire', 'reg',
    'always', 'always_ff', 'always_comb', 'always_latch', 'assign',
    'if', 'else', 'case', 'endcase', 'begin', 'end', 'for', 'while',
    'parameter', 'localparam', 'genvar', 'generate', 'endgenerate',
    'posedge', 'negedge', 'or', 'and', 'not', 'xor', 'xnor',
    'nand', 'nor', 'buf', 'bufif0', 'bufif1'],
  typeKeywords: ['logic', 'bit', 'int', 'byte', 'shortint', 'longint',
    'unsigned', 'signed'],
  operators: ['=', '+=', '-=', '&=', '|=', '^=', '<<=', '>>=',
    '==', '!=', '===', '!==', '<', '>', '<=', '>=', '&&', '||', '!'],
  symbols: /[=><!~?:&|+\-*/^%]+/,
  digits: /\d+(_+\d+)*/,
  tokenizer: {
    root: [
      [/[a-zA-Z_]\w*/, {
        cases: {
          '@keywords': 'keyword',
          '@typeKeywords': 'type',
          '@default': 'identifier',
        },
      }],
      { include: '@whitespace' },
      [/[{}()[\]]/, '@brackets'],
      [/@symbols/, {
        cases: {
          '@operators': 'operator',
          '@default': '',
        },
      }],
      [/\d+/, 'number'],
      [/"([^"\\]|\\.)*$/, 'string.invalid'],
      [/"[^"]*"/, 'string'],
      [/\/\/.*$/, 'comment'],
      [/\/\*/, 'comment', '@comment'],
    ],
    comment: [
      [/[^/*]+/, 'comment'],
      [/\*\//, 'comment', '@pop'],
      [/[/*]/, 'comment'],
    ],
    whitespace: [
      [/[ \t\r\n]+/, 'white'],
    ],
  },
};
```

Also create a Monarch tokenizer for Verilog (reuses the Silica one with Verilog-specific keywords).

### React Components

**`EditorPanel.tsx`** — Wraps `@monaco-editor/react`:
```tsx
import Editor from '@monaco-editor/react';

interface EditorPanelProps {
  filePath: string;
  content: string;
  language: string;
  onChange: (value: string) => void;
  onSave: () => void;
}

export function EditorPanel({ filePath, content, language, onChange, onSave }: EditorPanelProps) {
  return (
    <Editor
      height="100%"
      language={language}
      value={content}
      theme="vs-dark"
      onChange={(v) => onChange(v || '')}
      onMount={(editor) => {
        editor.addCommand(
          monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS,
          onSave
        );
      }}
      options={{
        fontSize: 14,
        minimap: { enabled: true },
        wordWrap: 'on',
        automaticLayout: true,
      }}
    />
  );
}
```

**`PanelLayout.tsx`** — Split panel layout using CSS flexbox (no external dep):
```tsx
// Horizontal/vertical split panels with draggable dividers
// Initial layout: Editor (left 60%), Side panel (right 40%)
// Side panel tabs: Problems, Output, Documentation, Waveform, Layout
```

### Editor State (`stores/editorStore.ts`)

```typescript
interface EditorState {
  openFiles: Map<string, FileState>;
  activeFile: string | null;
  unsavedChanges: Set<string>;
}

interface FileState {
  path: string;
  content: string;
  language: 'silica' | 'verilog' | 'tptir' | 'toml' | 'unknown';
  cursorPosition: { line: number; column: number };
  scrollPosition: number;
}
```

### Verification

1. `cargo tauri dev` opens the app with Monaco editor
2. File > Open loads a `.silica` file from disk
3. Silica keywords get syntax highlighting
4. Ctrl+S saves the file back to disk
5. Dirty indicator (dot on tab) shows unsaved changes
6. Multiple files can be open in tabs

---

## Sub-Phase 5.3: Build Pipeline & Dashboard

**Goal**: Rust backend wraps all tool crate APIs as Tauri IPC commands. Build dashboard shows pipeline progress, logs, and errors.

### Files to Create

```
tpt-silicon-app/src-tauri/src/
├── commands/
│   ├── mod.rs                          # Re-exports all commands
│   ├── file_io.rs                      # (from 5.2)
│   ├── lint.rs                         # tpt-silicon-lint IPC wrapper
│   ├── fmt.rs                          # tpt-silicon-fmt IPC wrapper
│   ├── synth.rs                        # tpt-silicon-synth IPC wrapper
│   ├── sim.rs                          # tpt-silicon-sim IPC wrapper
│   ├── doc.rs                          # tpt-silicon-doc IPC wrapper
│   ├── drc.rs                          # tpt-silicon-drc IPC wrapper
│   ├── place.rs                        # tpt-silicon-place IPC wrapper
│   └── pipeline.rs                     # Build orchestrator
├── state.rs                            # Shared app state (Arc<Mutex<>>)
└── events.rs                           # Tauri event emission helpers

tpt-silicon-app/ui/src/
├── components/
│   ├── Dashboard/
│   │   ├── BuildDashboard.tsx          # Main dashboard panel
│   │   ├── PipelineProgress.tsx        # Step-by-step pipeline progress
│   │   ├── LogOutput.tsx              # Scrollable log console
│   │   ├── ErrorList.tsx              # Errors with file:line links
│   │   └── BuildControls.tsx          # Run/stop/clean buttons
│   └── StatusBar.tsx                   # Bottom status bar (build state, cursor pos)
├── hooks/
│   ├── usePipeline.ts                  # Pipeline state management
│   └── useBuildEvents.ts              # Listen to Tauri build events
└── types/
    └── pipeline.ts                     # PipelineStep, BuildEvent types
```

### Files to Modify

- `tpt-silicon-app/src-tauri/Cargo.toml`: Add all tool crate dependencies
- `tpt-silicon-app/src-tauri/src/lib.rs`: Register all IPC commands
- `tpt-silicon-app/src-tauri/src/main.rs`: Set up shared state, event system

### Rust Backend: Tool Wrappers

Each tool gets a thin IPC command that wraps the existing lib.rs API. Pattern:

```rust
// commands/lint.rs
use tpt_silicon_lint::{lint, all_rules, Finding, LintCtx, Severity};
use serde::Serialize;

#[derive(Serialize)]
pub struct LintDiagnostic {
    pub rule: String,
    pub severity: String,
    pub message: String,
    pub line: u32,
    pub column: u32,
}

#[tauri::command]
pub fn run_lint(source: String, filename: String) -> Result<Vec<LintDiagnostic>, String> {
    let (file, diags) = tpt_silicon_parse::parse(&source);
    if !diags.is_empty() {
        return Err(format!("Parse errors: {:?}", diags));
    }
    let ctx = LintCtx::new(&file, &source, &filename);
    let rules = all_rules();
    let findings = lint(&ctx, &rules);

    Ok(findings.into_iter().map(|f| LintDiagnostic {
        rule: f.rule.to_string(),
        severity: match f.severity {
            Severity::Error => "error".into(),
            Severity::Warning => "warning".into(),
            Severity::Info => "info".into(),
        },
        message: f.message,
        line: f.line,
        column: f.column,
    }).collect())
}
```

```rust
// commands/synth.rs
use serde::Serialize;

#[derive(Serialize)]
pub struct SynthResult {
    pub modules: usize,
    pub total_gates: usize,
    pub optimization_log: Vec<String>,
}

#[tauri::command]
pub fn run_synth(ir_bytes: Vec<u8>) -> Result<SynthResult, String> {
    let program = tpt_silicon_ir::from_bytes(&ir_bytes).map_err(|e| e.to_string())?;
    let result = tpt_silicon_synth::synthesize(&program);
    Ok(SynthResult {
        modules: result.modules.len(),
        total_gates: result.modules.iter().map(|m| m.body.len()).sum(),
        optimization_log: vec!["Synthesis complete".into()],
    })
}
```

```rust
// commands/sim.rs — streaming via Tauri events
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn run_sim(
    app: AppHandle,
    ir_bytes: Vec<u8>,
    clock: String,
    cycles: u64,
) -> Result<(), String> {
    let program = tpt_silicon_ir::from_bytes(&ir_bytes).map_err(|e| e.to_string())?;
    let module = program.modules.into_iter().next()
        .ok_or("No modules in program")?;

    tokio::task::spawn_blocking(move || {
        let mut sim = tpt_silicon_sim::Simulator::new(module);
        let clock_net = sim.net_id(&clock);

        for cycle in 0..cycles {
            sim.clock_edge(&clock, tpt_silicon_ir::Edge::Pos);
            sim.eval_comb();
            sim.tick(&clock);

            // Emit signal snapshot for each cycle
            let snapshot: Vec<(String, String)> = sim.module.signals.iter()
                .enumerate()
                .map(|(id, sig)| {
                    let val = sim.state.get(&(id as u32)).copied()
                        .unwrap_or(tpt_silicon_sim::Value::x(sig.ty.width));
                    (sig.name.clone(), val.to_string())
                })
                .collect();

            app.emit("sim-cycle", serde_json::json!({
                "cycle": cycle,
                "signals": snapshot,
            })).ok();

            if cycle % 1000 == 0 {
                app.emit("sim-progress", serde_json::json!({
                    "current": cycle,
                    "total": cycles,
                })).ok();
            }
        }

        app.emit("sim-done", ()).ok();
    }).await.map_err(|e| e.to_string())?;

    Ok(())
}
```

```rust
// commands/drc.rs
use serde::Serialize;

#[derive(Serialize)]
pub struct DrcReport {
    pub total_violations: usize,
    pub errors: usize,
    pub warnings: usize,
    pub violations: Vec<DrcViolation>,
}

#[derive(Serialize)]
pub struct DrcViolation {
    pub rule: String,
    pub severity: String,
    pub message: String,
    pub x: i64,
    pub y: i64,
    pub width: u64,
    pub height: u64,
    pub auto_fix: Option<String>,
}

#[tauri::command]
pub fn run_drc(layout_json: String) -> Result<DrcReport, String> {
    let layout: tpt_silicon_layout::Layout = serde_json::from_str(&layout_json)
        .map_err(|e| e.to_string())?;
    let pdk = tpt_silicon_pdk::Sky130Hd;
    let result = tpt_silicon_drc::check(&layout, &pdk);

    Ok(DrcReport {
        total_violations: result.summary.total_violations,
        errors: result.summary.errors,
        warnings: result.summary.warnings,
        violations: result.violations.into_iter().map(|v| DrcViolation {
            rule: v.rule,
            severity: format!("{:?}", v.severity).to_lowercase(),
            message: v.message,
            x: v.location.x,
            y: v.location.y,
            width: v.location.w,
            height: v.location.h,
            auto_fix: v.auto_fix.map(|f| format!("{:?}", f)),
        }).collect(),
    })
}
```

```rust
// commands/pipeline.rs — Build orchestrator
use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
pub struct PipelineStep {
    pub name: String,
    pub status: String,  // "pending" | "running" | "success" | "error" | "skipped"
    pub message: Option<String>,
}

#[tauri::command]
pub async fn run_pipeline(
    app: AppHandle,
    source_path: String,
) -> Result<(), String> {
    let source = std::fs::read_to_string(&source_path)
        .map_err(|e| e.to_string())?;

    let steps = vec![
        "parse", "lint", "synth", "sim", "drc"
    ];

    // Emit initial state
    let pipeline_state: Vec<PipelineStep> = steps.iter().map(|s| PipelineStep {
        name: s.to_string(),
        status: "pending".into(),
        message: None,
    }).collect();
    app.emit("pipeline-update", &pipeline_state).ok();

    // Step 1: Parse
    app.emit("pipeline-update", vec![PipelineStep {
        name: "parse".into(), status: "running".into(), message: None,
    }]).ok();

    let (file, diags) = tpt_silicon_parse::parse(&source);
    if !diags.is_empty() {
        app.emit("pipeline-update", vec![PipelineStep {
            name: "parse".into(), status: "error".into(),
            message: Some(format!("{} parse errors", diags.len())),
        }]).ok();
        return Err(format!("Parse failed: {} errors", diags.len()));
    }
    app.emit("pipeline-update", vec![PipelineStep {
        name: "parse".into(), status: "success".into(), message: None,
    }]).ok();

    // Step 2: Lint
    // ... similar pattern for lint, synth, sim, drc

    app.emit("pipeline-done", ()).ok();
    Ok(())
}
```

### Shared App State (`state.rs`)

```rust
use std::sync::{Arc, Mutex};
use std::collections::HashMap;

pub struct AppState {
    pub open_files: HashMap<String, FileState>,
    pub project_root: Option<String>,
}

pub struct FileState {
    pub content: String,
    pub dirty: bool,
    pub ir_cache: Option<Vec<u8>>,  // Cached TPT IR bincode
}
```

### React: Build Dashboard (`BuildDashboard.tsx`)

```tsx
// Shows pipeline steps with status icons (pending/running/success/error)
// Each step is a row: [icon] [step name] [status message]
// Log output panel below shows stdout/stderr from each step
// Error list at bottom with clickable file:line links
```

### Verification

1. Click "Build" button in the dashboard
2. Pipeline progresses through parse → lint → synth → sim → drc
3. Each step shows real-time status (pending → running → success)
4. Log output shows tool messages
5. Errors highlight with red status
6. Errors click to navigate to source location

---

## Sub-Phase 5.4: Lint Integration in Monaco

**Goal**: Real-time linting as the user types. Diagnostics appear as squiggly underlines in the editor and in the Problems panel.

### Files to Create

```
tpt-silicon-app/ui/src/
├── components/
│   └── Problems/
│       └── ProblemsPanel.tsx           # Lint findings list with navigation
├── hooks/
│   └── useLint.ts                      # Debounced lint trigger + diagnostics
└── utils/
    └── diagnostics.ts                  # Convert LintDiagnostic → Monaco marker
```

### Files to Modify

- `tpt-silicon-app/ui/src/components/Editor/EditorPanel.tsx`: Wire up diagnostic markers
- `tpt-silicon-app/ui/src/components/Dashboard/BuildDashboard.tsx`: Add Problems tab

### React: useLint Hook

```typescript
import { useEffect, useRef, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { editor } from 'monaco-editor';

interface LintDiagnostic {
  rule: string;
  severity: 'error' | 'warning' | 'info';
  message: string;
  line: number;
  column: number;
}

export function useLint(
  editorRef: React.RefObject<editor.IStandaloneCodeEditor | null>,
  filePath: string,
  content: string
) {
  const debounceRef = useRef<NodeJS.Timeout>();

  const updateDiagnostics = useCallback(async (source: string) => {
    if (!editorRef.current) return;

    try {
      const diagnostics: LintDiagnostic[] = await invoke('run_lint', {
        source,
        filename: filePath,
      });

      const model = editorRef.current.getModel();
      if (!model) return;

      const markers: editor.IMarkerData[] = diagnostics.map((d) => ({
        severity: d.severity === 'error' ? 8 : d.severity === 'warning' ? 4 : 2,
        startLineNumber: d.line,
        startColumn: d.column,
        endLineNumber: d.line,
        endColumn: d.column + 1,
        message: `[${d.rule}] ${d.message}`,
      }));

      monaco.editor.setModelMarkers(model, 'tpt-silicon-lint', markers);
    } catch (err) {
      console.error('Lint failed:', err);
    }
  }, [editorRef, filePath]);

  useEffect(() => {
    clearTimeout(debounceRef.current);
    debounceRef.current = setTimeout(() => updateDiagnostics(content), 500);
    return () => clearTimeout(debounceRef.current);
  }, [content, updateDiagnostics]);
}
```

### Verification

1. Open a `.silica` file with intentional errors
2. Red/yellow squiggly underlines appear after typing pauses
3. Hover shows the lint rule ID and message
4. Problems panel lists all findings with file:line navigation
5. Fixing the error removes the underline

---

## Sub-Phase 5.5: tpt-silicon-wave Panel (Waveform Viewer)

**Goal**: Waveform viewer panel that loads VCD files and displays signal waveforms. Start with Canvas 2D rendering, plan for WebGPU later.

### Architecture

The waveform viewer has two halves:
1. **Backend** (`tpt-silicon-wave` library crate): VCD parsing, chunked loading, signal extraction
2. **Frontend** (React component): Canvas-based waveform rendering, zoom/pan/cursors

### Files to Create/Modify

```
tpt-silicon-wave/src/
├── lib.rs                              # (MODIFY) Add VCD parsing, waveform data types
├── vcd.rs                              # VCD file parser
├── waveform.rs                         # WaveformSession: chunked data, signal queries
└── protocol.rs                         # Protocol decoder types (UART, SPI stubs)

tpt-silicon-app/src-tauri/src/commands/
└── wave.rs                             # Tauri IPC: load VCD, query signals

tpt-silicon-app/ui/src/
├── components/
│   └── Waveform/
│       ├── WaveformPanel.tsx            # Main waveform viewer panel
│       ├── WaveformCanvas.tsx           # Canvas 2D rendering
│       ├── WaveformToolbar.tsx          # Zoom/pan/cursor controls
│       ├── SignalList.tsx               # Signal tree with grouping
│       └── CursorOverlay.tsx            # Time cursors + measurements
├── hooks/
│   └── useWaveform.ts                  # Waveform data management
└── utils/
    └── waveformRenderer.ts             # Canvas 2D drawing routines
```

### tpt-silicon-wave Library Crate (`tpt-silicon-wave/src/lib.rs`)

Replace the stub with a real library:

```rust
pub mod vcd;
pub mod waveform;
pub mod protocol;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signal {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub direction: SignalDirection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignalDirection { Input, Output, Internal }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimePoint {
    pub time: u64,
    pub value: String,  // Binary string representation
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveformChunk {
    pub signal_id: u32,
    pub start_index: usize,
    pub points: Vec<TimePoint>,
}

pub struct WaveformSession {
    pub signals: Vec<Signal>,
    pub time_range: (u64, u64),
    chunks: Vec<WaveformChunk>,
}

impl WaveformSession {
    pub fn from_vcd(vcd_content: &str) -> Result<Self, String> {
        vcd::parse_vcd(vcd_content)
    }

    pub fn get_chunk(&self, signal_id: u32, start: usize, count: usize) -> &[TimePoint] {
        // Return visible chunk for virtual scrolling
        &[]
    }
}
```

### Rust IPC (`commands/wave.rs`)

```rust
#[tauri::command]
pub fn load_vcd(path: String) -> Result<WaveformSessionData, String> {
    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let session = tpt_silicon_wave::WaveformSession::from_vcd(&content)?;
    Ok(WaveformSessionData {
        signals: session.signals,
        time_range: session.time_range,
    })
}

#[tauri::command]
pub fn get_waveform_data(
    signal_ids: Vec<u32>,
    start_time: u64,
    end_time: u64,
) -> Result<Vec<Vec<(u64, String)>>, String> {
    // Return signal data for the visible time range
    Ok(vec![])
}
```

### React: Canvas-Based Waveform Rendering

```typescript
// waveformRenderer.ts
export function renderWaveforms(
  ctx: CanvasRenderingContext2D,
  signals: SignalData[],
  visibleRange: TimeRange,
  canvasWidth: number,
  canvasHeight: number,
  options: RenderOptions
) {
  ctx.clearRect(0, 0, canvasWidth, canvasHeight);

  const pixelsPerSecond = canvasWidth / (visibleRange.end - visibleRange.start);
  const signalHeight = options.signalHeight || 30;
  const signalGap = options.signalGap || 2;

  signals.forEach((signal, i) => {
    const y = i * (signalHeight + signalGap);
    renderSignal(ctx, signal, y, signalHeight, visibleRange, pixelsPerSecond);
  });
}

function renderSignal(
  ctx: CanvasRenderingContext2D,
  signal: SignalData,
  y: number,
  height: number,
  range: TimeRange,
  pps: number
) {
  // Digital signal: draw high/low transitions as step function
  ctx.strokeStyle = '#4ade80';  // green for active signals
  ctx.lineWidth = 1.5;
  ctx.beginPath();

  let lastY = y + height; // low state
  signal.transitions.forEach((transition) => {
    const x = (transition.time - range.start) * pps;
    const newY = transition.value === '1' ? y : y + height;
    ctx.lineTo(x, lastY);
    ctx.lineTo(x, newY);
    lastY = newY;
  });

  ctx.stroke();
}
```

### Future: WebGPU Upgrade Path

The Canvas 2D renderer handles designs with <10K signals and <1M samples well. For the spec's 10GB VCD target:

1. Replace `WaveformCanvas.tsx` with a WebGPU renderer using `wgpu` npm package
2. Implement chunked loading: only load visible time range from disk
3. Add virtual scrolling: only render visible signals
4. Use GPU instancing for drawing thousands of signal transitions

This is a separate optimization pass — the Canvas version works for real designs in the near term.

### Verification

1. Click "Open VCD" button in waveform panel
2. Load a VCD file produced by tpt-silicon-sim
3. Signal names appear in left sidebar
4. Waveforms render as digital step functions
5. Zoom with mouse wheel, pan with drag
6. Two cursors show time difference measurement

---

## Sub-Phase 5.6: Layout Editor + DRC Overlay

**Goal**: Visualize physical layouts from `tpt-silicon-place` and overlay DRC violations from `tpt-silicon-drc`.

### Files to Create

```
tpt-silicon-app/src-tauri/src/commands/
└── layout.rs                           # Layout + DRC IPC commands

tpt-silicon-app/ui/src/
├── components/
│   └── Layout/
│       ├── LayoutPanel.tsx              # Main layout viewer panel
│       ├── LayoutCanvas.tsx             # Canvas 2D layout rendering
│       ├── DrcOverlay.tsx               # DRC violation highlights
│       ├── LayoutToolbar.tsx            # Zoom/pan/layer toggle/DRC controls
│       └── LayerPanel.tsx               # Layer visibility toggles
├── hooks/
│   └── useLayout.ts                    # Layout data + DRC state
└── utils/
    ├── layoutRenderer.ts               # Cell placement + routing rendering
    └── drcRenderer.ts                  # Violation overlay rendering
```

### Rust Backend

```rust
// commands/layout.rs
use serde::Serialize;

#[derive(Serialize)]
pub struct LayoutData {
    pub name: String,
    pub die_area: DieArea,
    pub cell_count: u32,
    pub utilisation: f64,
    pub cells: Vec<CellData>,
    pub wires: Vec<WireData>,
}

#[derive(Serialize)]
pub struct DieArea {
    pub x: i64, pub y: i64,
    pub width: u64, pub height: u64,
}

#[derive(Serialize)]
pub struct CellData {
    pub name: String,
    pub x: i64, pub y: i64,
    pub width: u64, pub height: u64,
    pub cell_type: String,
    pub layer: String,
}

#[derive(Serialize)]
pub struct WireData {
    pub net_name: String,
    pub points: Vec<(i64, i64)>,
    pub layer: String,
    pub width: u64,
}

#[tauri::command]
pub fn load_layout(layout_json: String) -> Result<LayoutData, String> {
    let layout: tpt_silicon_layout::Layout = serde_json::from_str(&layout_json)
        .map_err(|e| e.to_string())?;

    Ok(LayoutData {
        name: layout.name,
        die_area: DieArea {
            x: layout.die_area.x, y: layout.die_area.y,
            width: layout.die_area.w, height: layout.die_area.h,
        },
        cell_count: layout.metadata.cell_count,
        utilisation: layout.metadata.utilisation,
        cells: layout.placements.iter().map(|p| CellData {
            name: p.cell_name.clone(),
            x: p.x, y: p.y,
            width: p.width as u64, height: 2720, // row_height
            cell_type: p.cell_type.clone(),
            layer: "NWELL".into(),
        }).collect(),
        wires: layout.routing.wires.iter().map(|w| WireData {
            net_name: w.net_name.clone(),
            points: w.points.clone(),
            layer: format!("M{}", w.layer),
            width: w.width,
        }).collect(),
    })
}
```

### React: Layout Canvas Rendering

The layout canvas renders:
- Die area boundary (dashed rectangle)
- Cell placements (filled rectangles, color-coded by cell type)
- Routing wires (lines, color-coded by metal layer)
- DRC violations (red/yellow highlights with semi-transparent overlay)

Layer toggling: each metal layer (M1-M5, poly, diffusion) can be shown/hidden.

### DRC Overlay

When DRC runs, violations are overlaid on the layout canvas:
- Red semi-transparent rectangles for errors
- Yellow for warnings
- Hover shows violation details
- Click navigates to the violation location

### Verification

1. Load a layout from tpt-silicon-place output
2. Cells render as colored rectangles within the die area
3. Routing wires render as colored lines on metal layers
4. Run DRC → violations appear as colored overlays
5. Toggle metal layers on/off
6. Zoom/pan works

---

## Sub-Phase 5.7: Documentation Viewer

**Goal**: Render tpt-silicon-doc Markdown output in a preview panel.

### Files to Create

```
tpt-silicon-app/src-tauri/src/commands/
└── doc.rs                              # tpt-silicon-doc IPC wrapper

tpt-silicon-app/ui/src/
├── components/
│   └── Docs/
│       └── DocViewer.tsx                # Markdown renderer panel
```

### Rust Backend

```rust
// commands/doc.rs
use serde::Serialize;

#[derive(Serialize)]
pub struct DocOutput {
    pub markdown: String,
    pub module_count: usize,
}

#[tauri::command]
pub fn generate_docs(source_path: String) -> Result<DocOutput, String> {
    let source = std::fs::read_to_string(&source_path)
        .map_err(|e| e.to_string())?;
    let (file, _diags) = tpt_silicon_parse::parse(&source);

    let input = tpt_silicon_doc::DocInput {
        name: std::path::Path::new(&source_path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        file: &file,
    };

    let markdown = tpt_silicon_doc::generate_markdown(&[input]);

    Ok(DocOutput {
        markdown,
        module_count: 1, // TODO: count from AST
    })
}
```

### React: DocViewer

Use a simple Markdown-to-HTML renderer (e.g., `react-markdown` or just `dangerouslySetInnerHTML` with a sanitization library). The panel renders the Markdown output from tpt-silicon-doc with a table of contents sidebar.

### Verification

1. Click "Docs" button for an open file
2. Markdown documentation renders in the panel
3. Module hierarchy, port tables, signal tables display correctly

---

## Sub-Phase 5.8: Project Management

**Goal**: Project open/close, file tree, build configuration, file watching.

### Files to Create

```
tpt-silicon-app/src-tauri/src/
├── commands/
│   └── project.rs                      # Project management IPC
├── watcher.rs                          # File system watcher (notify crate)

tpt-silicon-app/ui/src/
├── components/
│   └── Sidebar/
│       ├── FileTree.tsx                 # File explorer tree
│       ├── ProjectSettings.tsx          # Build config panel
│       └── SearchPanel.tsx              # Text search across project
```

### Rust Backend

```rust
// commands/project.rs
use serde::Serialize;

#[derive(Serialize)]
pub struct ProjectInfo {
    pub root: String,
    pub name: String,
    pub files: Vec<ProjectFile>,
}

#[derive(Serialize)]
pub struct ProjectFile {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub children: Option<Vec<ProjectFile>>,
}

#[tauri::command]
pub fn open_project(root: String) -> Result<ProjectInfo, String> {
    // Scan directory recursively
    // Filter for .silica, .v, .vhd, .toml files
    // Build tree structure
    Ok(ProjectInfo { root: root.clone(), name: "project".into(), files: vec![] })
}

#[tauri::command]
pub fn get_build_config(project_root: String) -> Result<BuildConfig, String> {
    // Read tpt-silicon.toml if it exists
    Ok(BuildConfig::default())
}
```

File watching uses the `notify` crate in the Tauri backend:
```rust
use notify::{Watcher, RecursiveMode, Event};

// Watch project root for .silica/.v file changes
// On change: emit "file-changed" event to frontend
// Frontend re-parses the changed file and updates diagnostics
```

### Verification

1. File tree shows project files
2. Double-click opens file in editor
3. Creating/modifying files outside the app triggers refresh
4. Build configuration panel shows project settings

---

## Sub-Phase 5.9: Cross-Platform Packaging

**Goal**: Build installers for Windows (.msi/.exe), macOS (.dmg), and Linux (.deb/.AppImage).

### Files to Create/Modify

- `tpt-silicon-app/src-tauri/tauri.conf.json`: Add bundle config
- `tpt-silicon-app/src-tauri/Cargo.toml`: Add bundler features

### Tauri Bundle Config

```json
{
  "bundle": {
    "active": true,
    "targets": "all",
    "identifier": "com.tpt.silicon",
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ],
    "windows": {
      "nsis": { "installMode": "both" },
      "webviewInstallMode": { "type": "embedBootstrapper" }
    },
    "macOS": {
      "dmg": {},
      "minimumSystemVersion": "10.15"
    },
    "linux": {
      "deb": {},
      "appimage": {}
    }
  }
}
```

### Build Commands

```bash
# Development
cargo tauri dev

# Production build (all platforms)
cargo tauri build

# Platform-specific
cargo tauri build --target x86_64-pc-windows-msvc    # Windows
cargo tauri build --target x86_64-apple-darwin         # macOS Intel
cargo tauri build --target aarch64-apple-darwin         # macOS ARM
cargo tauri build --target x86_64-unknown-linux-gnu     # Linux
```

### Verification

1. `cargo tauri build` produces installers in `tpt-silicon-app/src-tauri/target/release/bundle/`
2. Windows: .exe installer runs and installs TPT Silicon
3. macOS: .dmg mounts and拖到Applications
4. Linux: .deb installs via dpkg
5. App launches and all features work

---

## Dependency Graph

```
5.1 Tauri Shell ─────────────────────┐
                                      │
5.2 Monaco Editor ──────┐            │
                        │            │
5.3 Build Dashboard ────┼────────────┤
                        │            │
5.4 Lint Integration ◄──┘            │
                                     │
5.5 tpt-silicon-wave Panel ◄────────────────┘
                                     │
5.6 Layout + DRC Panel ◄─────────────┤
                                     │
5.7 Documentation Viewer ◄───────────┤
                                     │
5.8 Project Management ◄─────────────┘
                  │
                  ▼
5.9 Packaging
```

## Parallelization Opportunities

These sub-phases can be worked on in parallel after 5.1:

| Track A (Editor) | Track B (Backend) | Track C (Panels) |
|-----------------|-------------------|-------------------|
| 5.2 Monaco Editor | 5.3 Build Dashboard | 5.8 Project Management |
| 5.4 Lint Integration | — | 5.7 Documentation Viewer |
| — | — | 5.5 Waveform Viewer |
| — | — | 5.6 Layout + DRC |

## Recommended Implementation Order

For fastest path to a working, shippable increment:

1. **Week 1-2**: 5.1 (Tauri Shell) + 5.2 (Monaco Editor) — get code editing working
2. **Week 3-4**: 5.3 (Build Dashboard) — wrap all tool APIs as IPC commands
3. **Week 5**: 5.4 (Lint Integration) — editor now has real-time feedback
4. **Week 6-7**: 5.5 (Waveform Viewer) — Canvas-based, functional
5. **Week 8**: 5.6 (Layout + DRC) — Canvas-based, functional
6. **Week 9**: 5.7 (Doc Viewer) + 5.8 (Project Management)
7. **Week 10**: 5.9 (Packaging) — cross-platform installers

## Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Tauri v2 API instability | Blocks all frontend work | Pin exact Tauri version, vendor if needed |
| Monaco bundle size (~10MB) | Slow startup | Lazy-load Monaco, use dynamic imports |
| WebGPU browser support | Waveform viewer inaccessible | Canvas 2D fallback (start here) |
| Tool crate API changes | IPC wrappers break | Keep thin wrappers, isolate API surface |
| VCD parsing for large files | Memory pressure | Chunked loading from day one (don't load all into memory) |
| Cross-platform CI | Packaging fails on some OS | Test on all three platforms in CI early |
| Silica syntax highlighting | Incomplete highlighting | Start with keywords, iterate on community feedback |
| Concurrent Tauri commands | Race conditions on shared state | Use `Mutex<AppState>` with clear ownership |

## Key Technical Decisions

1. **No WebGPU in first pass** — Canvas 2D for waveform + layout rendering. WebGPU upgrade is an optimization, not a feature gate.
2. **Thin IPC wrappers** — Each Rust command is <30 lines. Business logic stays in the existing tool crates.
3. **Debounced linting** — 500ms debounce on typing before lint runs. Avoids hammering the backend.
4. **Tauri events for streaming** — Simulation progress, build updates use Tauri's event system, not IPC responses.
5. **No AI panel** — Per spec, AI is Phase 7. Leave a collapsible placeholder in the layout.
6. **No Schematic Editor** — Not in this phase. The spec lists it but no crate implements it yet.

---

*End of Phase 5 Implementation Plan*
