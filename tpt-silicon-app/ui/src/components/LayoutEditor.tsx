import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, CheckCircle, Layers, Grid } from "lucide-react";

interface LayoutCell {
  name: string;
  cell_type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
}

interface LayoutNet {
  name: string;
  layer: string;
  width: number;
}

interface DrcViolation {
  rule: string;
  severity: string;
  message: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

interface LayoutInfo {
  cells: LayoutCell[];
  nets: LayoutNet[];
  violations: DrcViolation[];
  width: number;
  height: number;
}

interface LayoutEditorProps {
  layoutFile: string | null;
}

export default function LayoutEditor({ layoutFile }: LayoutEditorProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [layout, setLayout] = useState<LayoutInfo | null>(null);
  const [showGrid, setShowGrid] = useState(true);
  const [showDrc, setShowDrc] = useState(true);
  const [selectedCell, setSelectedCell] = useState<string | null>(null);
  const [zoom] = useState(1);
  const [pan] = useState({ x: 0, y: 0 });
  const [cellColors] = useState<Map<string, string>>(new Map());

  useEffect(() => {
    if (!layoutFile) return;

    invoke<LayoutInfo>("load_layout", { layoutFile })
      .then(setLayout)
      .catch(console.error);
  }, [layoutFile]);

  const getCellColor = useCallback(
    (cell: LayoutCell) => {
      if (cellColors.has(cell.cell_type)) {
        return cellColors.get(cell.cell_type)!;
      }
      const hue = (cell.name.charCodeAt(0) * 37) % 360;
      return `hsl(${hue}, 60%, 40%)`;
    },
    [cellColors]
  );

  const drawLayout = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || !layout) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const width = canvas.width;
    const height = canvas.height;

    // Clear
    ctx.fillStyle = "#11111b";
    ctx.fillRect(0, 0, width, height);

    ctx.save();
    ctx.translate(pan.x, pan.y);
    ctx.scale(zoom, zoom);

    // Draw grid
    if (showGrid) {
      ctx.strokeStyle = "#1e1e2e";
      ctx.lineWidth = 0.5;
      const gridSize = 10;
      for (let x = 0; x <= layout.width; x += gridSize) {
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, layout.height);
        ctx.stroke();
      }
      for (let y = 0; y <= layout.height; y += gridSize) {
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(layout.width, y);
        ctx.stroke();
      }
    }

    // Draw cells
    layout.cells.forEach((cell) => {
      const color = getCellColor(cell);
      ctx.fillStyle = color;
      ctx.strokeStyle = selectedCell === cell.name ? "#f5e0dc" : "#313244";
      ctx.lineWidth = selectedCell === cell.name ? 2 : 1;

      ctx.save();
      ctx.translate(cell.x + cell.width / 2, cell.y + cell.height / 2);
      ctx.rotate((cell.rotation * Math.PI) / 180);
      ctx.fillRect(-cell.width / 2, -cell.height / 2, cell.width, cell.height);
      ctx.strokeRect(-cell.width / 2, -cell.height / 2, cell.width, cell.height);

      // Cell name
      ctx.fillStyle = "#cdd6f4";
      ctx.font = "8px monospace";
      ctx.textAlign = "center";
      ctx.fillText(cell.name, 0, 3);
      ctx.restore();
    });

    // Draw DRC violations
    if (showDrc && layout.violations.length > 0) {
      layout.violations.forEach((v) => {
        ctx.strokeStyle = "#f38ba8";
        ctx.lineWidth = 2;
        ctx.setLineDash([4, 4]);
        ctx.strokeRect(v.x1, v.y1, v.x2 - v.x1, v.y2 - v.y1);
        ctx.setLineDash([]);

        // Violation marker
        ctx.fillStyle = "#f38ba8";
        ctx.beginPath();
        ctx.arc(v.x1, v.y1, 4, 0, Math.PI * 2);
        ctx.fill();
      });
    }

    ctx.restore();

    // Draw origin
    ctx.fillStyle = "#a6e3a1";
    ctx.fillRect(10, height - 26, 16, 16);
    ctx.fillStyle = "#11111b";
    ctx.font = "bold 10px monospace";
    ctx.textAlign = "center";
    ctx.fillText("O", 18, height - 14);
  }, [layout, showGrid, showDrc, selectedCell, zoom, pan, getCellColor]);

  useEffect(() => {
    drawLayout();
  }, [drawLayout]);

  const handleCanvasClick = useCallback(
    (e: React.MouseEvent<HTMLCanvasElement>) => {
      if (!layout) return;

      const canvas = canvasRef.current;
      if (!canvas) return;

      const rect = canvas.getBoundingClientRect();
      const x = (e.clientX - rect.left - pan.x) / zoom;
      const y = (e.clientY - rect.top - pan.y) / zoom;

      const clicked = layout.cells.find(
        (c) => x >= c.x && x <= c.x + c.width && y >= c.y && y <= c.y + c.height
      );

      setSelectedCell(clicked?.name || null);
    },
    [layout, zoom, pan]
  );

  return (
    <div className="h-full flex flex-col bg-panel-bg">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-panel-border">
        <span className="text-xs font-semibold text-text-secondary">Layout Editor</span>
        <div className="flex items-center gap-2">
          <button
            onClick={() => setShowGrid(!showGrid)}
            className={`p-1 rounded ${showGrid ? "bg-panel-hover text-text-primary" : "text-text-muted"}`}
            title="Toggle grid"
          >
            <Grid size={14} />
          </button>
          <button
            onClick={() => setShowDrc(!showDrc)}
            className={`p-1 rounded ${showDrc ? "bg-panel-hover text-text-primary" : "text-text-muted"}`}
            title="Toggle DRC overlay"
          >
            <Layers size={14} />
          </button>
        </div>
      </div>

      {/* Info bar */}
      {layout && (
        <div className="flex items-center gap-4 px-3 py-1 border-b border-panel-border text-[10px] text-text-muted">
          <span>Cells: {layout.cells.length}</span>
          <span>Nets: {layout.nets.length}</span>
          <span>
            {layout.violations.length > 0 ? (
              <span className="flex items-center gap-1 text-accent-red">
                <AlertTriangle size={10} />
                {layout.violations.length} DRC violation(s)
              </span>
            ) : (
              <span className="flex items-center gap-1 text-accent-green">
                <CheckCircle size={10} />
                DRC clean
              </span>
            )}
          </span>
          <span>
            Size: {layout.width.toFixed(1)} x {layout.height.toFixed(1)} um
          </span>
        </div>
      )}

      {/* Canvas */}
      <div className="flex-1 relative overflow-hidden">
        <canvas
          ref={canvasRef}
          width={800}
          height={600}
          className="w-full h-full cursor-crosshair"
          onClick={handleCanvasClick}
        />

        {/* Cell info tooltip */}
        {selectedCell && layout && (
          <div className="absolute top-2 right-2 bg-panel-header border border-panel-border rounded p-2 text-xs">
            <div className="font-semibold text-text-primary">{selectedCell}</div>
            {layout.cells
              .filter((c) => c.name === selectedCell)
              .map((c) => (
                <div key={c.name} className="text-text-muted mt-1">
                  <div>Type: {c.cell_type}</div>
                  <div>
                    Pos: ({c.x.toFixed(1)}, {c.y.toFixed(1)})
                  </div>
                  <div>
                    Size: {c.width.toFixed(1)} x {c.height.toFixed(1)}
                  </div>
                </div>
              ))}
          </div>
        )}
      </div>

      {/* DRC violations list */}
      {showDrc && layout && layout.violations.length > 0 && (
        <div className="border-t border-panel-border max-h-32 overflow-y-auto">
          {layout.violations.map((v, i) => (
            <div key={i} className="flex items-center gap-2 px-3 py-1 text-xs hover:bg-panel-hover">
              <AlertTriangle size={12} className="text-accent-red shrink-0" />
              <span className="text-text-primary">{v.message}</span>
              <span className="text-text-muted ml-auto">{v.rule}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
