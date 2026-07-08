import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Play, Pause, SkipForward, RotateCcw, ZoomIn, ZoomOut } from "lucide-react";

interface SignalInfo {
  name: string;
  width: number;
  signal_type: string;
}

interface WaveformViewerProps {
  vcdPath: string | null;
}

export default function WaveformViewer({ vcdPath }: WaveformViewerProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [signals, setSignals] = useState<SignalInfo[]>([]);
  const [selectedSignals, setSelectedSignals] = useState<Set<string>>(new Set());
  const [timeRange] = useState({ start: 0, end: 1000 });
  const [_zoom, setZoom] = useState(1);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);

  useEffect(() => {
    if (!vcdPath) return;

    invoke<SignalInfo[]>("parse_vcd_signals", { vcdPath })
      .then(setSignals)
      .catch(console.error);
  }, [vcdPath]);

  const drawWaveform = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const width = canvas.width;
    const height = canvas.height;

    // Clear
    ctx.fillStyle = "#1e1e2e";
    ctx.fillRect(0, 0, width, height);

    // Draw grid
    ctx.strokeStyle = "#313244";
    ctx.lineWidth = 1;

    const signalHeight = 24;
    const headerWidth = 150;
    const visibleSignals = signals.filter((s) => selectedSignals.has(s.name));

    // Horizontal grid lines
    for (let i = 0; i <= visibleSignals.length; i++) {
      const y = i * signalHeight;
      ctx.beginPath();
      ctx.moveTo(headerWidth, y);
      ctx.lineTo(width, y);
      ctx.stroke();
    }

    // Time markers
    const timeSpan = timeRange.end - timeRange.start;
    const numMarkers = 10;
    ctx.fillStyle = "#6c7086";
    ctx.font = "10px monospace";
    for (let i = 0; i <= numMarkers; i++) {
      const x = headerWidth + (i / numMarkers) * (width - headerWidth);
      const time = timeRange.start + (i / numMarkers) * timeSpan;
      ctx.fillText(`${time}`, x, height - 4);
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, height - 16);
      ctx.stroke();
    }

    // Draw signals
    visibleSignals.forEach((signal, idx) => {
      const y = idx * signalHeight;

      // Signal name
      ctx.fillStyle = "#cdd6f4";
      ctx.font = "11px monospace";
      ctx.fillText(signal.name, 4, y + signalHeight / 2 + 4);

      // Waveform (simplified rectangular wave)
      ctx.strokeStyle = "#89b4fa";
      ctx.lineWidth = 1.5;
      ctx.beginPath();

      const segWidth = (width - headerWidth) / 10;
      for (let i = 0; i < 10; i++) {
        const x = headerWidth + i * segWidth;
        const isHigh = (i + idx) % 3 !== 0;
        const waveY = isHigh ? y + 4 : y + signalHeight - 4;

        if (i === 0) {
          ctx.moveTo(x, waveY);
        } else {
          ctx.lineTo(x, waveY);
        }
        ctx.lineTo(x + segWidth, waveY);
      }
      ctx.stroke();
    });

    // Current time indicator
    if (currentTime >= timeRange.start && currentTime <= timeRange.end) {
      const x =
        headerWidth +
        ((currentTime - timeRange.start) / (timeRange.end - timeRange.start)) *
          (width - headerWidth);
      ctx.strokeStyle = "#f38ba8";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, height);
      ctx.stroke();
    }
  }, [signals, selectedSignals, timeRange, currentTime]);

  useEffect(() => {
    drawWaveform();
  }, [drawWaveform]);

  const toggleSignal = (name: string) => {
    setSelectedSignals((prev) => {
      const next = new Set(prev);
      if (next.has(name)) {
        next.delete(name);
      } else {
        next.add(name);
      }
      return next;
    });
  };

  const selectAll = () => {
    setSelectedSignals(new Set(signals.map((s) => s.name)));
  };

  const clearSelection = () => {
    setSelectedSignals(new Set());
  };

  return (
    <div className="h-full flex flex-col bg-panel-bg">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-panel-border">
        <span className="text-xs font-semibold text-text-secondary">Waveform Viewer</span>
        <div className="flex items-center gap-1">
          <button
            onClick={() => setZoom((z) => Math.min(z * 1.5, 10))}
            className="p-1 hover:bg-panel-hover rounded text-text-muted"
          >
            <ZoomIn size={14} />
          </button>
          <button
            onClick={() => setZoom((z) => Math.max(z / 1.5, 0.1))}
            className="p-1 hover:bg-panel-hover rounded text-text-muted"
          >
            <ZoomOut size={14} />
          </button>
        </div>
      </div>

      {/* Controls */}
      <div className="flex items-center gap-2 px-3 py-1 border-b border-panel-border">
        <button
          onClick={() => setIsPlaying(!isPlaying)}
          className="p-1 hover:bg-panel-hover rounded text-text-muted"
        >
          {isPlaying ? <Pause size={14} /> : <Play size={14} />}
        </button>
        <button
          onClick={() => setCurrentTime(timeRange.start)}
          className="p-1 hover:bg-panel-hover rounded text-text-muted"
        >
          <RotateCcw size={14} />
        </button>
        <button
          onClick={() => setCurrentTime(Math.min(currentTime + 100, timeRange.end))}
          className="p-1 hover:bg-panel-hover rounded text-text-muted"
        >
          <SkipForward size={14} />
        </button>
        <div className="flex-1 h-1 bg-panel-surface rounded-full mx-2">
          <div
            className="h-full bg-accent-blue rounded-full transition-all"
            style={{
              width: `${((currentTime - timeRange.start) / (timeRange.end - timeRange.start)) * 100}%`,
            }}
          />
        </div>
        <span className="text-[10px] text-text-muted font-mono">{currentTime}</span>
      </div>

      {/* Signal list and waveform */}
      <div className="flex-1 flex overflow-hidden">
        {/* Signal list */}
        <div className="w-40 border-r border-panel-border overflow-y-auto">
          <div className="flex items-center gap-1 px-2 py-1 border-b border-panel-border">
            <button
              onClick={selectAll}
              className="text-[10px] text-text-muted hover:text-text-secondary"
            >
              All
            </button>
            <button
              onClick={clearSelection}
              className="text-[10px] text-text-muted hover:text-text-secondary"
            >
              None
            </button>
          </div>
          {signals.map((signal) => (
            <div
              key={signal.name}
              onClick={() => toggleSignal(signal.name)}
              className={`flex items-center gap-1 px-2 py-1 text-xs cursor-pointer ${
                selectedSignals.has(signal.name)
                  ? "bg-panel-hover text-text-primary"
                  : "text-text-muted hover:bg-panel-hover"
              }`}
            >
              <div
                className={`w-2 h-2 rounded-full ${
                  selectedSignals.has(signal.name) ? "bg-accent-blue" : "bg-panel-active"
                }`}
              />
              <span className="truncate font-mono text-[11px]">{signal.name}</span>
            </div>
          ))}
          {signals.length === 0 && (
            <div className="text-center text-text-muted text-xs py-4">
              {vcdPath ? "Loading signals..." : "No VCD file loaded"}
            </div>
          )}
        </div>

        {/* Waveform canvas */}
        <div className="flex-1 relative">
          <canvas
            ref={canvasRef}
            width={800}
            height={400}
            className="w-full h-full"
          />
        </div>
      </div>
    </div>
  );
}
