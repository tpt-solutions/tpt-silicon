import { useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Play,
  Square,
  CheckCircle,
  XCircle,
  Clock,
  AlertTriangle,
  Info,
  Trash2,
} from "lucide-react";

interface BuildStep {
  step: string;
  status: string;
  message: string;
  duration_ms?: number;
}

interface LintFinding {
  file: string;
  line: number;
  column: number;
  severity: string;
  message: string;
  rule: string;
}

interface BuildResult {
  success: boolean;
  steps: BuildStep[];
  findings: LintFinding[];
  output_files: string[];
}

interface BuildDashboardProps {
  projectRoot: string | null;
  mainFile: string | null;
}

export default function BuildDashboard({ projectRoot, mainFile }: BuildDashboardProps) {
  const [isBuilding, setIsBuilding] = useState(false);
  const [result, setResult] = useState<BuildResult | null>(null);
  const [logs, setLogs] = useState<string[]>([]);
  const [activeTab, setActiveTab] = useState<"steps" | "logs" | "problems">("steps");

  const addLog = useCallback((msg: string) => {
    setLogs((prev) => [...prev, `[${new Date().toLocaleTimeString()}] ${msg}`]);
  }, []);

  const handleBuild = useCallback(async () => {
    if (!projectRoot || !mainFile || isBuilding) return;

    setIsBuilding(true);
    setResult(null);
    setLogs([]);
    addLog("Starting build...");

    try {
      const buildResult = await invoke<BuildResult>("run_full_build", {
        projectRoot,
        mainFile,
      });

      setResult(buildResult);

      for (const step of buildResult.steps) {
        const icon = step.status === "Success" ? "✓" : step.status === "Failed" ? "✗" : "○";
        addLog(`${icon} ${step.step}: ${step.message} (${step.duration_ms || 0}ms)`);
      }

      if (buildResult.findings.length > 0) {
        addLog(`Found ${buildResult.findings.length} lint finding(s)`);
      }

      addLog(buildResult.success ? "Build succeeded" : "Build failed");
    } catch (err) {
      addLog(`Build error: ${err}`);
    } finally {
      setIsBuilding(false);
    }
  }, [projectRoot, mainFile, isBuilding, addLog]);

  const handleLint = useCallback(async () => {
    if (!projectRoot) return;

    setIsBuilding(true);
    addLog("Running linter...");

    try {
      const findings = await invoke<LintFinding[]>("run_lint", {
        projectRoot,
        files: [],
      });

      setResult((prev) => ({
        success: findings.length === 0,
        steps: prev?.steps || [],
        findings,
        output_files: [],
      }));

      addLog(`Found ${findings.length} lint finding(s)`);
    } catch (err) {
      addLog(`Lint error: ${err}`);
    } finally {
      setIsBuilding(false);
    }
  }, [projectRoot, addLog]);

  const clearLogs = useCallback(() => {
    setLogs([]);
    setResult(null);
  }, []);

  const getStepIcon = (status: string) => {
    switch (status) {
      case "Success":
        return <CheckCircle size={14} className="text-accent-green" />;
      case "Failed":
        return <XCircle size={14} className="text-accent-red" />;
      case "Running":
        return <Clock size={14} className="text-accent-yellow animate-spin" />;
      default:
        return <div className="w-3.5 h-3.5 rounded-full border border-text-muted" />;
    }
  };

  const getSeverityIcon = (severity: string) => {
    switch (severity) {
      case "error":
        return <XCircle size={12} className="text-accent-red" />;
      case "warning":
        return <AlertTriangle size={12} className="text-accent-yellow" />;
      default:
        return <Info size={12} className="text-accent-blue" />;
    }
  };

  return (
    <div className="h-full flex flex-col bg-panel-bg border-t border-panel-border">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-panel-border">
        <div className="flex items-center gap-2">
          <button
            onClick={handleBuild}
            disabled={!projectRoot || !mainFile || isBuilding}
            className="flex items-center gap-1 px-3 py-1 bg-accent-blue/20 hover:bg-accent-blue/30 text-accent-blue rounded text-xs font-medium disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {isBuilding ? (
              <>
                <Square size={12} />
                Building...
              </>
            ) : (
              <>
                <Play size={12} />
                Build
              </>
            )}
          </button>
          <button
            onClick={handleLint}
            disabled={!projectRoot || isBuilding}
            className="flex items-center gap-1 px-3 py-1 bg-panel-hover hover:bg-panel-active text-text-secondary rounded text-xs disabled:opacity-50"
          >
            Lint
          </button>
        </div>
        <div className="flex items-center gap-1">
          <button
            onClick={clearLogs}
            className="p-1 hover:bg-panel-hover rounded text-text-muted"
            title="Clear logs"
          >
            <Trash2 size={12} />
          </button>
        </div>
      </div>

      {/* Tabs */}
      <div className="flex border-b border-panel-border">
        {(["steps", "logs", "problems"] as const).map((tab) => (
          <button
            key={tab}
            onClick={() => setActiveTab(tab)}
            className={`px-3 py-1.5 text-xs capitalize ${
              activeTab === tab
                ? "text-text-primary border-b-2 border-accent-blue"
                : "text-text-muted hover:text-text-secondary"
            }`}
          >
            {tab}
            {tab === "problems" && result && result.findings.length > 0 && (
              <span className="ml-1 px-1 bg-accent-red/20 text-accent-red rounded text-[10px]">
                {result.findings.length}
              </span>
            )}
          </button>
        ))}
      </div>

      {/* Content */}
      <div className="flex-1 overflow-auto">
        {activeTab === "steps" && (
          <div className="p-2">
            {result?.steps.map((step, i) => (
              <div key={i} className="flex items-center gap-2 py-1.5 px-2 hover:bg-panel-hover rounded">
                {getStepIcon(step.status)}
                <span className="text-xs text-text-primary capitalize">{step.step}</span>
                <span className="text-xs text-text-muted flex-1 truncate">{step.message}</span>
                {step.duration_ms !== undefined && (
                  <span className="text-[10px] text-text-muted">{step.duration_ms}ms</span>
                )}
              </div>
            ))}
            {!result && !isBuilding && (
              <div className="text-center text-text-muted text-xs py-8">
                No build yet. Click "Build" to start.
              </div>
            )}
          </div>
        )}

        {activeTab === "logs" && (
          <div className="p-2 font-mono text-xs">
            {logs.map((log, i) => (
              <div key={i} className="text-text-secondary py-0.5">
                {log}
              </div>
            ))}
            {logs.length === 0 && (
              <div className="text-center text-text-muted py-8">No logs yet</div>
            )}
          </div>
        )}

        {activeTab === "problems" && (
          <div className="p-2">
            {result?.findings.map((finding, i) => (
              <div
                key={i}
                className="flex items-start gap-2 py-1.5 px-2 hover:bg-panel-hover rounded cursor-pointer"
                onClick={() => {
                  // Could emit event to navigate to file
                }}
              >
                {getSeverityIcon(finding.severity)}
                <div className="flex-1 min-w-0">
                  <div className="text-xs text-text-primary truncate">{finding.message}</div>
                  <div className="text-[10px] text-text-muted">
                    {finding.file}:{finding.line}:{finding.column} ({finding.rule})
                  </div>
                </div>
              </div>
            ))}
            {result && result.findings.length === 0 && (
              <div className="text-center text-text-muted text-xs py-8">No problems found</div>
            )}
            {!result && (
              <div className="text-center text-text-muted text-xs py-8">No results yet</div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
