import { useRef, useEffect, useCallback } from "react";
import Editor, { OnMount } from "@monaco-editor/react";
import { invoke } from "@tauri-apps/api/core";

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

export default function CodeEditor({ filePath, onContentChange, onLintResults }: CodeEditorProps) {
  const editorRef = useRef<any>(null);
  const monacoRef = useRef<any>(null);

  const defineSilicaLanguage = useCallback((monaco: any) => {
    monaco.languages.register({ id: "silica" });
    monaco.languages.setMonarchTokensProvider("silica", {
      keywords: [
        "module", "endmodule", "input", "output", "inout",
        "wire", "reg", "logic", "parameter", "localparam",
        "assign", "always", "always_ff", "always_comb", "always_latch",
        "if", "else", "case", "endcase", "for", "while", "begin", "end",
        "posedge", "negedge", "or", "and", "not", "xor",
        "initial", "final", "generate", "endgenerate",
        "task", "endtask", "function", "endfunction",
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
        }
      });
    },
    [filePath, defineSilicaLanguage]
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
      }
    },
    [onContentChange]
  );

  const handleLint = useCallback(async () => {
    if (!filePath || !editorRef.current) return;

    try {
      const findings = await invoke<LintFinding[]>("run_lint", {
        projectRoot: filePath.substring(0, filePath.lastIndexOf("\\")),
        files: [filePath.split("\\").pop() || ""],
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

      monaco.editor.setModelMarkers(model, "tpt-lint", markers);
    } catch (err) {
      console.error("Failed to lint:", err);
    }
  }, [filePath, onLintResults]);

  useEffect(() => {
    if (filePath && editorRef.current) {
      const disposable = editorRef.current.onDidChangeModelContent(() => {
        // Auto-lint on change (debounced)
      });
      return () => disposable?.dispose();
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
      {/* Lint trigger button */}
      <button
        onClick={handleLint}
        className="absolute top-2 right-2 z-10 px-2 py-1 text-xs bg-panel-hover hover:bg-panel-active rounded text-text-secondary"
        title="Run linter (Ctrl+Shift+L)"
      >
        Lint
      </button>
    </div>
  );
}
