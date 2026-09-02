import { useRef, useEffect, useCallback } from "react";
import Editor, { OnMount } from "@monaco-editor/react";
import { invoke } from "@tauri-apps/api/core";
import {
  initializeLsp,
  didOpen,
  didChange,
  didSave,
  lspSeverityToMonaco,
  type Diagnostic,
} from "../lsp/client";

interface CodeEditorProps {
  filePath: string | null;
  onContentChange?: (content: string) => void;
  onLintResults?: (findings: LintFinding[]) => void;
}

interface LintFinding {
  file: string;
  line: number;
  column: number;
  severity: string;
  message: string;
  rule: string;
}

let lspInitialized = false;
const fileVersions = new Map<string, number>();

function isSilicaFile(path: string): boolean {
  return path.endsWith(".silica");
}

function toFileUri(path: string): string {
  return "file:///" + path.replace(/\\/g, "/");
}

export default function CodeEditor({ filePath, onContentChange, onLintResults }: CodeEditorProps) {
  const editorRef = useRef<any>(null);
  const monacoRef = useRef<any>(null);

  const defineSilicaLanguage = useCallback((monaco: any) => {
    monaco.languages.register({ id: "silica" });
    monaco.languages.setMonarchTokensProvider("silica", {
      keywords: [
        "module", "let", "on", "when", "otherwise", "match", "enum", "struct",
        "trait", "impl", "Reg", "Wire", "In", "Out", "InOut",
        "Bit", "Clock", "Reset", "UInt", "IInt", "Fixed",
        "true", "false",
      ],
      typeKeywords: ["int", "integer", "real", "time", "bit", "byte", "shortint", "longint"],
      symbols: /[=><!~?:&|+\-*/^%]+/,
      tokenizer: {
        root: [
          [/[a-zA-Z_$][\w$]*/, {
            cases: {
              "@keywords": "keyword",
              "@typeKeywords": "type",
              identifier: "identifier",
            },
          }],
          { include: "@whitespace" },
          [/[{}()]/, "delimiter.bracket"],
          [/\d+\.\d+([eE][-+]?\d+)?/, "number.float"],
          [/\d+/, "number"],
          [/["]/, { token: "string.quote", next: "@string" }],
          [/`/, { token: "preprocessor", next: "@preprocessor" }],
        ],
        whitespace: [
          [/[ \t\r\n]+/, "white"],
          [/\/\/.*$/, "comment"],
          [/\/\*/, "comment", "@comment"],
        ],
        comment: [
          [/[^/*]+/, "comment"],
          [/\*\//, "comment", "@pop"],
          [/[/*]/, "comment"],
        ],
        string: [
          [/[^\\"]+/, "string"],
          [/\\./, "string.escape"],
          [/"/, { token: "string.quote", next: "@pop" }],
        ],
        preprocessor: [
          [/[a-zA-Z_]\w*/, "preprocessor"],
          [/[^a-zA-Z_]/, { token: "preprocessor", next: "@pop" }],
        ],
      },
    });

    monaco.editor.defineTheme("tpt-dark", {
      base: "vs-dark",
      inherit: true,
      rules: [
        { token: "keyword", foreground: "cba6f7" },
        { token: "type", foreground: "89b4fa" },
        { token: "string", foreground: "a6e3a1" },
        { token: "number", foreground: "fab387" },
        { token: "comment", foreground: "6c7086", fontStyle: "italic" },
        { token: "preprocessor", foreground: "f9e2af" },
        { token: "identifier", foreground: "cdd6f4" },
      ],
      colors: {
        "editor.background": "#1e1e2e",
        "editor.foreground": "#cdd6f4",
        "editor.lineHighlightBackground": "#31324450",
        "editor.selectionBackground": "#45475a",
        "editor.inactiveSelectionBackground": "#313244",
        "editorCursor.foreground": "#f5e0dc",
        "editorLineNumber.foreground": "#6c7086",
        "editorLineNumber.activeForeground": "#cdd6f4",
        "editorIndentGuide.background": "#313244",
        "editorIndentGuide.activeBackground": "#45475a",
        "editorWidget.background": "#181825",
        "editorWidget.border": "#313244",
        "input.background": "#11111b",
        "input.border": "#313244",
        "input.foreground": "#cdd6f4",
        "list.hoverBackground": "#313244",
        "scrollbarSlider.background": "#45475a80",
        "scrollbarSlider.hoverBackground": "#585b70",
      },
    });
  }, []);

  // Apply LSP diagnostics to Monaco markers
  const applyLspDiagnostics = useCallback(
    (uri: string, diagnostics: Diagnostic[]) => {
      const monaco = monacoRef.current;
      if (!monaco) return;

      // Find the model matching this URI
      const models = monaco.editor.getModels();
      const model = models.find((m: any) => {
        const modelUri = m.uri.toString();
        return modelUri === uri || uri.endsWith(modelUri);
      });
      if (!model) return;

      const markers = diagnostics.map((d) => ({
        severity: lspSeverityToMonaco(d.severity),
        startLineNumber: d.range.start.line + 1,
        startColumn: d.range.start.character + 1,
        endLineNumber: d.range.end.line + 1,
        endColumn: d.range.end.character + 1,
        message: d.message,
        source: typeof d.code === "string" ? d.code : "silica-lsp",
      }));

      monaco.editor.setModelMarkers(model, "silica-lsp", markers);
    },
    [],
  );

  // Initialize LSP once
  useEffect(() => {
    if (!lspInitialized) {
      lspInitialized = true;
      initializeLsp({
        onPublishDiagnostics: (params) => {
          applyLspDiagnostics(params.uri, params.diagnostics);
        },
      }).catch((err) => {
        console.error("Failed to initialize LSP:", err);
        lspInitialized = false;
      });
    }
  }, [applyLspDiagnostics]);

  const handleEditorMount: OnMount = useCallback(
    (editor, monaco) => {
      editorRef.current = editor;
      monacoRef.current = monaco;

      defineSilicaLanguage(monaco);
      monaco.editor.setTheme("tpt-dark");

      editor.updateOptions({
        fontSize: 14,
        fontFamily: "'JetBrains Mono', 'Fira Code', monospace",
        minimap: { enabled: true, scale: 1 },
        scrollBeyondLastLine: false,
        renderWhitespace: "selection",
        bracketPairColorization: { enabled: true },
        autoClosingBrackets: "always",
        autoClosingQuotes: "always",
        formatOnPaste: true,
        formatOnType: true,
        tabSize: 4,
        wordWrap: "off",
        smoothScrolling: true,
        cursorBlinking: "smooth",
        cursorSmoothCaretAnimation: "on",
      });

      // Register save command (Ctrl+S)
      editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
        if (filePath && editorRef.current) {
          const content = editorRef.current.getValue();
          invoke("write_file", { path: filePath, content }).then(() => {
            console.log("File saved:", filePath);
          });
          // Notify LSP server of save
          if (isSilicaFile(filePath)) {
            didSave(toFileUri(filePath));
          }
        }
      });
    },
    [filePath, defineSilicaLanguage],
  );

  const handleFileLoad = useCallback(async () => {
    if (!filePath || !editorRef.current) return;

    try {
      const content = await invoke<string>("read_file", { path: filePath });
      const language = await invoke<string>("get_file_language", { path: filePath });

      const model = editorRef.current.getModel();
      if (model) {
        const langId = language === "silica" ? "silica" : language;
        monacoRef.current?.editor.setModelLanguage(model, langId);
      }

      editorRef.current.setValue(content);
      editorRef.current.revealLine(1);

      // Send didOpen to LSP for Silica files
      if (isSilicaFile(filePath)) {
        const uri = toFileUri(filePath);
        fileVersions.set(uri, 1);
        didOpen(uri, "silica", content);
      }
    } catch (err) {
      console.error("Failed to load file:", err);
    }
  }, [filePath]);

  useEffect(() => {
    handleFileLoad();
  }, [handleFileLoad]);

  const handleChange = useCallback(
    (value: string | undefined) => {
      if (value !== undefined) {
        onContentChange?.(value);

        // Send didChange to LSP for Silica files
        if (filePath && isSilicaFile(filePath)) {
          const uri = toFileUri(filePath);
          const version = (fileVersions.get(uri) ?? 1) + 1;
          fileVersions.set(uri, version);
          didChange(uri, value, version);
        }
      }
    },
    [filePath, onContentChange],
  );

  // Manual lint for Verilog files only (Silica uses LSP live diagnostics)
  const handleLint = useCallback(async () => {
    if (!filePath || !editorRef.current) return;
    if (isSilicaFile(filePath)) return; // LSP handles Silica

    try {
      const lastSlash = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
      const findings = await invoke<LintFinding[]>("run_lint", {
        projectRoot: filePath.substring(0, lastSlash),
        files: [filePath.substring(lastSlash + 1)],
      });
      onLintResults?.(findings);

      const monaco = monacoRef.current;
      if (!monaco) return;

      const model = editorRef.current.getModel();
      if (!model) return;

      const markers = findings.map((f) => ({
        severity:
          f.severity === "error"
            ? monaco.MarkerSeverity.Error
            : f.severity === "warning"
            ? monaco.MarkerSeverity.Warning
            : monaco.MarkerSeverity.Info,
        startLineNumber: f.line,
        startColumn: f.column,
        endLineNumber: f.line,
        endColumn: f.column + 1,
        message: f.message,
        source: f.rule,
      }));

      monaco.editor.setModelMarkers(model, "tpt-silicon-lint", markers);
    } catch (err) {
      console.error("Failed to lint:", err);
    }
  }, [filePath, onLintResults]);

  // Clear old lint markers when switching to a Silica file (LSP takes over)
  useEffect(() => {
    if (filePath && isSilicaFile(filePath) && editorRef.current) {
      const monaco = monacoRef.current;
      const model = editorRef.current.getModel();
      if (monaco && model) {
        monaco.editor.setModelMarkers(model, "tpt-silicon-lint", []);
      }
    }
  }, [filePath]);

  if (!filePath) {
    return (
      <div className="h-full flex items-center justify-center bg-panel-bg text-text-muted">
        <div className="text-center">
          <div className="text-4xl mb-4 opacity-30">{"{ }"}</div>
          <p className="text-sm">Select a file to edit</p>
        </div>
      </div>
    );
  }

  const isVerilog = filePath.endsWith(".v") || filePath.endsWith(".sv") || filePath.endsWith(".svh");

  return (
    <div className="h-full relative">
      <Editor
        height="100%"
        defaultLanguage="plaintext"
        theme="tpt-dark"
        onMount={handleEditorMount}
        onChange={handleChange}
        options={{
          padding: { top: 8 },
        }}
      />
      {/* Lint button — only shown for Verilog files (Silica uses live LSP diagnostics) */}
      {isVerilog && (
        <button
          onClick={handleLint}
          className="absolute top-2 right-2 z-10 px-2 py-1 text-xs bg-panel-hover hover:bg-panel-active rounded text-text-secondary"
          title="Run linter"
        >
          Lint
        </button>
      )}
    </div>
  );
}
