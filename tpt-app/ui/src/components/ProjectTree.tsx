import { useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  FolderOpen,
  FileCode,
  FileText,
  ChevronRight,
  ChevronDown,
  Search,
  RefreshCw,
} from "lucide-react";

interface ProjectFile {
  name: string;
  path: string;
  is_dir: boolean;
  extension?: string;
  children?: ProjectFile[];
}

interface ProjectInfo {
  root: string;
  name: string;
  silica_files: string[];
  verilog_files: string[];
  has_manifest: boolean;
}

interface ProjectTreeProps {
  onFileSelect: (path: string) => void;
  selectedFile: string | null;
}

export default function ProjectTree({ onFileSelect, selectedFile }: ProjectTreeProps) {
  const [project, setProject] = useState<ProjectInfo | null>(null);
  const [files, setFiles] = useState<ProjectFile[]>([]);
  const [expandedDirs, setExpandedDirs] = useState<Set<string>>(new Set());
  const [searchQuery, setSearchQuery] = useState("");
  const [loading, setLoading] = useState(false);

  const handleOpenFolder = useCallback(async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Open Project Folder",
      });

      if (selected) {
        setLoading(true);
        const path = typeof selected === "string" ? selected : String(selected);
        const info = await invoke<ProjectInfo>("open_folder", { path });
        setProject(info);
        const treeFiles = await invoke<ProjectFile[]>("scan_directory", { path });
        setFiles(treeFiles);
        setExpandedDirs(new Set([path]));
        setLoading(false);
      }
    } catch (err) {
      console.error("Failed to open folder:", err);
      setLoading(false);
    }
  }, []);

  const toggleDir = useCallback(async (path: string) => {
    setExpandedDirs((prev) => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  }, []);

  const getFileIcon = (file: ProjectFile) => {
    if (file.is_dir) {
      return expandedDirs.has(file.path) ? (
        <ChevronDown size={14} className="text-text-muted" />
      ) : (
        <ChevronRight size={14} className="text-text-muted" />
      );
    }

    switch (file.extension) {
      case "silica":
        return <FileCode size={14} className="text-accent-purple" />;
      case "v":
      case "sv":
      case "svh":
        return <FileCode size={14} className="text-accent-blue" />;
      case "toml":
        return <FileText size={14} className="text-accent-yellow" />;
      default:
        return <FileText size={14} className="text-text-muted" />;
    }
  };

  const filterFiles = (files: ProjectFile[], query: string): ProjectFile[] => {
    if (!query) return files;
    return files
      .filter(
        (f) =>
          f.name.toLowerCase().includes(query.toLowerCase()) ||
          (f.children && filterFiles(f.children, query).length > 0)
      )
      .map((f) => ({
        ...f,
        children: f.children ? filterFiles(f.children, query) : undefined,
      }));
  };

  const renderFileTree = (files: ProjectFile[], depth: number = 0) => {
    const filtered = filterFiles(files, searchQuery);
    return filtered.map((file) => (
      <div key={file.path}>
        <div
          className={`tree-item flex items-center gap-1 py-1 px-2 cursor-pointer text-sm ${
            selectedFile === file.path ? "selected bg-panel-hover" : ""
          }`}
          style={{ paddingLeft: `${depth * 12 + 8}px` }}
          onClick={() => {
            if (file.is_dir) {
              toggleDir(file.path);
            } else {
              onFileSelect(file.path);
            }
          }}
        >
          {getFileIcon(file)}
          <span className="text-text-primary truncate">{file.name}</span>
        </div>
        {file.is_dir && expandedDirs.has(file.path) && file.children && (
          <div>{renderFileTree(file.children, depth + 1)}</div>
        )}
      </div>
    ));
  };

  return (
    <div className="h-full flex flex-col bg-panel-bg border-r border-panel-border">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-panel-border">
        <span className="text-xs font-semibold text-text-secondary uppercase tracking-wider">
          Explorer
        </span>
        <div className="flex items-center gap-1">
          <button
            onClick={handleOpenFolder}
            className="p-1 hover:bg-panel-hover rounded"
            title="Open Folder"
          >
            <FolderOpen size={14} className="text-text-muted" />
          </button>
          {project && (
            <button
              onClick={() => {
                invoke<ProjectFile[]>("scan_directory", { path: project.root }).then(setFiles);
              }}
              className="p-1 hover:bg-panel-hover rounded"
              title="Refresh"
            >
              <RefreshCw size={14} className="text-text-muted" />
            </button>
          )}
        </div>
      </div>

      {/* Project info */}
      {project && (
        <div className="px-3 py-2 border-b border-panel-border">
          <div className="text-xs font-semibold text-text-primary">{project.name}</div>
          <div className="text-xs text-text-muted">
            {project.silica_files.length} .silica · {project.verilog_files.length} .v
          </div>
        </div>
      )}

      {/* Search */}
      <div className="px-2 py-1 border-b border-panel-border">
        <div className="flex items-center gap-1 px-2 py-1 bg-panel-surface rounded">
          <Search size={12} className="text-text-muted" />
          <input
            type="text"
            placeholder="Search files..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            className="bg-transparent text-xs text-text-primary placeholder-text-muted outline-none w-full"
          />
        </div>
      </div>

      {/* File tree */}
      <div className="flex-1 overflow-y-auto">
        {loading ? (
          <div className="flex items-center justify-center h-32 text-text-muted text-sm">
            Loading...
          </div>
        ) : files.length > 0 ? (
          renderFileTree(files)
        ) : (
          <button
            onClick={handleOpenFolder}
            className="w-full h-32 flex flex-col items-center justify-center gap-2 text-text-muted hover:text-text-secondary transition-colors"
          >
            <FolderOpen size={24} />
            <span className="text-xs">Open a project folder</span>
          </button>
        )}
      </div>
    </div>
  );
}
