import { useState, useCallback, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, X } from "lucide-react";
import ProjectTree from "./components/ProjectTree";
import CodeEditor from "./components/CodeEditor";
import BuildDashboard from "./components/BuildDashboard";
import WaveformViewer from "./components/WaveformViewer";
import LayoutEditor from "./components/LayoutEditor";
import StatusBar from "./components/StatusBar";

type BottomPanel = "build" | "waveform" | "layout";

interface LintFinding {
  file: string;
  line: number;
  column: number;
  severity: string;
  message: string;
  rule: string;
}

interface ToolStatus {
  name: string;
  available: boolean;
  path: string | null;
}

interface ToolsCheckResult {
  tools: ToolStatus[];
  all_available: boolean;
}

function App() {
  const [selectedFile, setSelectedFile] = useState<string | null>(null);
  const [projectRoot, setProjectRoot] = useState<string | null>(null);
  const [bottomPanel, setBottomPanel] = useState<BottomPanel>("build");
  const [isBuilding] = useState(false);
  const [lintFindings, setLintFindings] = useState<LintFinding[]>([]);
  const [showSidebar, setShowSidebar] = useState(true);
  const [showBottomPanel, setShowBottomPanel] = useState(true);
  const [toolsResult, setToolsResult] = useState<ToolsCheckResult | null>(null);
  const [dismissWarning, setDismissWarning] = useState(false);

  useEffect(() => {
    invoke<ToolsCheckResult>("check_tools")
      .then(setToolsResult)
      .catch(() => setToolsResult(null));
  }, []);

  const handleFileSelect = useCallback((path: string) => {
    setSelectedFile(path);
    // Extract project root from file path
    const parts = path.replace(/\\/g, "/").split("/");
    const srcIdx = parts.lastIndexOf("src");
    if (srcIdx > 0) {
      setProjectRoot(parts.slice(0, srcIdx).join("/"));
    } else {
      setProjectRoot(parts.slice(0, -1).join("/"));
    }
  }, []);

  const handleLintResults = useCallback((findings: LintFinding[]) => {
    setLintFindings(findings);
  }, []);

  const errorCount = lintFindings.filter((f) => f.severity === "error").length;
  const warningCount = lintFindings.filter((f) => f.severity === "warning").length;

  // Determine if we're viewing a VCD or layout file
  const isVcdFile = selectedFile?.endsWith(".vcd") || false;
  const isLayoutFile =
    selectedFile?.endsWith(".gds") ||
    selectedFile?.endsWith(".layout") ||
    selectedFile?.endsWith(".lef") ||
    false;

  return (
    <div className="h-screen bg-panel-surface text-text-primary flex flex-col">
      {/* Title bar area */}
      <header className="h-10 bg-panel-header border-b border-panel-border flex items-center px-4 shrink-0 select-none">
        <div className="flex items-center gap-2">
          <div className="w-5 h-5 bg-accent-purple rounded flex items-center justify-center">
            <span className="text-[10px] font-bold text-panel-surface">Si</span>
          </div>
          <span className="font-semibold text-sm">TPT Silicon IDE</span>
        </div>

        {/* Center tabs */}
        <div className="flex-1 flex justify-center">
          <div className="flex items-center gap-1">
            <button
              onClick={() => setShowSidebar(!showSidebar)}
              className={`px-2 py-0.5 text-xs rounded ${
                showSidebar ? "bg-panel-hover text-text-primary" : "text-text-muted"
              }`}
            >
              Explorer
            </button>
            <button
              onClick={() => {
                setShowBottomPanel(!showBottomPanel);
                setBottomPanel("build");
              }}
              className={`px-2 py-0.5 text-xs rounded ${
                bottomPanel === "build" && showBottomPanel
                  ? "bg-panel-hover text-text-primary"
                  : "text-text-muted"
              }`}
            >
              Build
            </button>
            <button
              onClick={() => {
                setShowBottomPanel(true);
                setBottomPanel("waveform");
              }}
              className={`px-2 py-0.5 text-xs rounded ${
                bottomPanel === "waveform" && showBottomPanel
                  ? "bg-panel-hover text-text-primary"
                  : "text-text-muted"
              }`}
            >
              Waveform
            </button>
            <button
              onClick={() => {
                setShowBottomPanel(true);
                setBottomPanel("layout");
              }}
              className={`px-2 py-0.5 text-xs rounded ${
                bottomPanel === "layout" && showBottomPanel
                  ? "bg-panel-hover text-text-primary"
                  : "text-text-muted"
              }`}
            >
              Layout
            </button>
          </div>
        </div>

        {/* Right side controls */}
        <div className="flex items-center gap-2">
          <button
            onClick={() => setShowBottomPanel(!showBottomPanel)}
            className="text-xs text-text-muted hover:text-text-secondary"
          >
            {showBottomPanel ? "Hide Panel" : "Show Panel"}
          </button>
        </div>
      </header>

      {/* Setup warning banner */}
      {toolsResult && !toolsResult.all_available && !dismissWarning && (
        <div className="bg-accent-yellow/10 border-b border-accent-yellow/30 px-4 py-2 flex items-center gap-3 shrink-0">
          <AlertTriangle size={14} className="text-accent-yellow shrink-0" />
          <div className="flex-1 text-xs text-text-secondary">
            <span className="font-medium text-accent-yellow">Missing tools: </span>
            {toolsResult.tools
              .filter((t) => !t.available)
              .map((t) => t.name)
              .join(", ")}
            <span className="text-text-muted ml-1">
              — build, lint, and simulation features will be unavailable.
            </span>
          </div>
          <button
            onClick={() => setDismissWarning(true)}
            className="p-0.5 hover:bg-panel-hover rounded text-text-muted shrink-0"
          >
            <X size={12} />
          </button>
        </div>
      )}

      {/* Main content area */}
      <div className="flex-1 flex overflow-hidden">
        {/* Sidebar */}
        {showSidebar && (
          <div className="w-64 shrink-0 border-r border-panel-border">
            <ProjectTree onFileSelect={handleFileSelect} selectedFile={selectedFile} />
          </div>
        )}

        {/* Main area */}
        <div className="flex-1 flex flex-col overflow-hidden">
          {/* Editor / Panel area */}
          <div className="flex-1 overflow-hidden">
            {isVcdFile ? (
              <WaveformViewer vcdPath={selectedFile} />
            ) : isLayoutFile ? (
              <LayoutEditor layoutFile={selectedFile} />
            ) : (
              <CodeEditor
                filePath={selectedFile}
                onLintResults={handleLintResults}
              />
            )}
          </div>

          {/* Bottom panel */}
          {showBottomPanel && (
            <div className="h-64 shrink-0 border-t border-panel-border">
              {bottomPanel === "build" && (
                <BuildDashboard
                  projectRoot={projectRoot}
                  mainFile={selectedFile}
                />
              )}
              {bottomPanel === "waveform" && (
                <WaveformViewer vcdPath={selectedFile} />
              )}
              {bottomPanel === "layout" && (
                <LayoutEditor layoutFile={selectedFile} />
              )}
            </div>
          )}
        </div>
      </div>

      {/* Status bar */}
      <StatusBar
        projectRoot={projectRoot}
        currentFile={selectedFile}
        isBuilding={isBuilding}
        lintErrorCount={errorCount}
        lintWarningCount={warningCount}
      />
    </div>
  );
}

export default App;
