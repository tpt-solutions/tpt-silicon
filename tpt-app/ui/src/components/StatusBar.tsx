import { useState, useEffect } from "react";
import {
  GitBranch,
  Wifi,
  WifiOff,
  CheckCircle,
  XCircle,
  AlertTriangle,
} from "lucide-react";

interface StatusBarProps {
  projectRoot: string | null;
  currentFile: string | null;
  isBuilding: boolean;
  lintErrorCount: number;
  lintWarningCount: number;
}

export default function StatusBar({
  projectRoot,
  currentFile,
  isBuilding,
  lintErrorCount,
  lintWarningCount,
}: StatusBarProps) {
  const [connectionStatus, setConnectionStatus] = useState<"connected" | "disconnected">(
    "disconnected"
  );

  useEffect(() => {
    // Simulate connection check
    const checkConnection = () => {
      setConnectionStatus(projectRoot ? "connected" : "disconnected");
    };
    checkConnection();
  }, [projectRoot]);

  const fileName = currentFile ? currentFile.split(/[/\\]/).pop() || currentFile : null;

  return (
    <div className="h-6 bg-panel-header border-t border-panel-border flex items-center px-3 text-[11px] text-text-muted select-none">
      {/* Left side */}
      <div className="flex items-center gap-4">
        {/* Project */}
        {projectRoot && (
          <div className="flex items-center gap-1">
            <GitBranch size={12} />
            <span>{projectRoot.split(/[/\\]/).pop()}</span>
          </div>
        )}

        {/* Current file */}
        {fileName && (
          <div className="flex items-center gap-1">
            <span className="text-text-secondary">{fileName}</span>
          </div>
        )}
      </div>

      {/* Right side */}
      <div className="ml-auto flex items-center gap-4">
        {/* Lint status */}
        {(lintErrorCount > 0 || lintWarningCount > 0) && (
          <div className="flex items-center gap-2">
            {lintErrorCount > 0 && (
              <div className="flex items-center gap-1 text-accent-red">
                <XCircle size={12} />
                <span>{lintErrorCount}</span>
              </div>
            )}
            {lintWarningCount > 0 && (
              <div className="flex items-center gap-1 text-accent-yellow">
                <AlertTriangle size={12} />
                <span>{lintWarningCount}</span>
              </div>
            )}
          </div>
        )}

        {lintErrorCount === 0 && lintWarningCount === 0 && projectRoot && (
          <div className="flex items-center gap-1 text-accent-green">
            <CheckCircle size={12} />
            <span>No issues</span>
          </div>
        )}

        {/* Build status */}
        {isBuilding && (
          <div className="flex items-center gap-1 text-accent-yellow">
            <div className="w-2 h-2 rounded-full bg-accent-yellow animate-pulse" />
            <span>Building...</span>
          </div>
        )}

        {/* Connection */}
        <div className="flex items-center gap-1">
          {connectionStatus === "connected" ? (
            <Wifi size={12} className="text-accent-green" />
          ) : (
            <WifiOff size={12} />
          )}
        </div>
      </div>
    </div>
  );
}
