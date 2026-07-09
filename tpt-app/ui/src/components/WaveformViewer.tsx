import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Play, Pause, SkipForward, RotateCcw, ZoomIn, ZoomOut } from "lucide-react";

interface SignalInfo {
  name: string;
  signal_id: string;
  width: number;
  signal_type: string;
}

interface WaveformViewerProps {
  vcdPath: string | null;
}

interface TimeValue {
  time: number;
  value: string;
}

const SIGNAL_HEIGHT = 24;
const HEADER_WIDTH = 150;
const COLORS = [
  "#89b4fa",
  "#a6e3a1",
  "#f9e2af",
  "#f38ba8",
  "#cba6f7",
  "#94e2d5",
  "#fab387",
  "#74c7ec",
];

export default function WaveformViewer({ vcdPath }: WaveformViewerProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const [signals, setSignals] = useState<SignalInfo[]>([]);
  const [selectedSignals, setSelectedSignals] = useState<Set<string>>(new Set());
  const [waveforms, setWaveforms] = useState<Map<string, TimeValue[]>>(new Map());
  const [timeRange, setTimeRange] = useState({ start: 0, end: 1000 });
  const [zoom, setZoom] = useState(1);
  const [scrollX, setScrollX] = useState(0);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [canvasSize, setCanvasSize] = useState({ width: 800, height: 400 });
  const animationRef = useRef<number>(0);

  // ResizeObserver for responsive canvas
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const { width, height } = entry.contentRect;
        setCanvasSize({ width: Math.floor(width), height: Math.floor(height) });
      }
    });

    observer.observe(container);
    return () => observer.disconnect();
  }, []);

  // Fetch signals when VCD path changes
  useEffect(() => {
    if (!vcdPath) {
      setSignals([]);
      setWaveforms(new Map());
      setSelectedSignals(new Set());
      return;
    }

    invoke<SignalInfo[]>("parse_vcd_signals", { vcdPath })
      .then((sigs) => {
        setSignals(sigs);
        setSelectedSignals(new Set(sigs.map((s) => s.name)));
      })
      .catch(console.error);

    invoke<number>("read_vcd_time_range", { vcdPath })
      .then((maxTime) => {
        if (maxTime > 0) {
          setTimeRange({ start: 0, end: maxTime });
        }
      })
      .catch(console.error);
  }, [vcdPath]);

  // Fetch waveform data for selected signals
  useEffect(() => {
    if (!vcdPath || selectedSignals.size === 0) {
      return;
    }

    const selectedInfo = signals.filter((s) => selectedSignals.has(s.name));
    if (selectedInfo.length === 0) return;

    Promise.all(
      selectedInfo.map((signal) =>
        invoke<[number, string][]>("read_vcd_values", {
          vcdPath,
          signalId: signal.signal_id,
          maxSamples: 10000,
        }).then((values) => ({
          name: signal.name,
          values: values.map(([time, value]) => ({ time, value })),
        }))
      )
    )
      .then((results) => {
        const map = new Map<string, TimeValue[]>();
        for (const r of results) {
          map.set(r.name, r.values);
        }
        setWaveforms(map);
      })
      .catch(console.error);
  }, [vcdPath, signals, selectedSignals]);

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

    const visibleSignals = signals.filter((s) => selectedSignals.has(s.name));
    const timeSpan = timeRange.end - timeRange.start;
    if (timeSpan <= 0 || visibleSignals.length === 0) return;

    const waveformWidth = width - HEADER_WIDTH;
    const pixelsPerUnit = waveformWidth / (timeSpan / zoom);
    const offset = scrollX;

    // Draw grid lines
    ctx.strokeStyle = "#313244";
    ctx.lineWidth = 1;

    // Horizontal grid lines
    for (let i = 0; i <= visibleSignals.length; i++) {
      const y = i * SIGNAL_HEIGHT;
      ctx.beginPath();
      ctx.moveTo(HEADER_WIDTH, y);
      ctx.lineTo(width, y);
      ctx.stroke();
    }

    // Time markers
    const visibleStart = timeRange.start + offset / pixelsPerUnit;
    const visibleEnd = visibleStart + waveformWidth / pixelsPerUnit;
    const clampedStart = Math.max(visibleStart, timeRange.start);
    const clampedEnd = Math.min(visibleEnd, timeRange.end);

    const numMarkers = Math.min(10, Math.max(2, waveformWidth / 80));
    ctx.fillStyle = "#6c7086";
    ctx.font = "10px monospace";
    ctx.textAlign = "center";

    for (let i = 0; i <= numMarkers; i++) {
      const frac = i / numMarkers;
      const time = clampedStart + frac * (clampedEnd - clampedStart);
      const x = HEADER_WIDTH + (time - timeRange.start) * pixelsPerUnit - offset;

      if (x < HEADER_WIDTH || x > width) continue;

      ctx.fillText(`${time}`, x, height - 4);
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, height - 16);
      ctx.stroke();
    }

    // Draw signals
    visibleSignals.forEach((signal, idx) => {
      const y = idx * SIGNAL_HEIGHT;
      const color = COLORS[idx % COLORS.length];

      // Signal name
      ctx.fillStyle = "#cdd6f4";
      ctx.font = "11px monospace";
      ctx.textAlign = "left";
      ctx.fillText(signal.name, 4, y + SIGNAL_HEIGHT / 2 + 4);

      // Draw waveform
      const values = waveforms.get(signal.name);
      if (!values || values.length === 0) {
        ctx.fillStyle = "#6c7086";
        ctx.font = "10px monospace";
        ctx.textAlign = "center";
        ctx.fillText("no data", HEADER_WIDTH + waveformWidth / 2, y + SIGNAL_HEIGHT / 2 + 3);
        return;
      }

      ctx.strokeStyle = color;
      ctx.lineWidth = 1.5;
      ctx.beginPath();

      const highY = y + 4;
      const lowY = y + SIGNAL_HEIGHT - 4;

      for (let i = 0; i < values.length; i++) {
        const { time, value } = values[i];
        const x = HEADER_WIDTH + (time - timeRange.start) * pixelsPerUnit - offset;

        if (x + 20 < HEADER_WIDTH) continue;
        if (x > width) break;

        const isHigh =
          value === "1" ||
          value === "x" ||
          value === "X" ||
          (value.length > 1 && parseInt(value, 2) > 0);
        const waveY = isHigh ? highY : lowY;

        // Draw transition from previous value
        if (i === 0) {
          ctx.moveTo(x, waveY);
        } else {
          const prevValue = values[i - 1].value;
          const prevIsHigh =
            prevValue === "1" ||
            prevValue === "x" ||
            prevValue === "X" ||
            (prevValue.length > 1 && parseInt(prevValue, 2) > 0);
          const prevY = prevIsHigh ? highY : lowY;

          if (prevY !== waveY) {
            ctx.lineTo(x, prevY);
            ctx.lineTo(x, waveY);
          }
        }

        // Draw hold until next transition
        const nextX =
          i < values.length - 1
            ? HEADER_WIDTH +
              (values[i + 1].time - timeRange.start) * pixelsPerUnit -
              offset
            : width;
        ctx.lineTo(Math.min(nextX, width), waveY);
      }

      ctx.stroke();
    });

    // Current time indicator
    if (currentTime >= timeRange.start && currentTime <= timeRange.end) {
      const x =
        HEADER_WIDTH +
        (currentTime - timeRange.start) * pixelsPerUnit -
        offset;
      if (x >= HEADER_WIDTH && x <= width) {
        ctx.strokeStyle = "#f38ba8";
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, height - 16);
        ctx.stroke();
      }
    }
  }, [signals, selectedSignals, waveforms, timeRange, currentTime, zoom, scrollX, canvasSize]);

  useEffect(() => {
    drawWaveform();
  }, [drawWaveform]);

  // Playback animation
  useEffect(() => {
    if (!isPlaying) {
      cancelAnimationFrame(animationRef.current);
      return;
    }

    let lastFrame = performance.now();
    const step = (now: number) => {
      const dt = now - lastFrame;
      lastFrame = now;
      const timeStep = (timeRange.end - timeRange.start) * (dt / 5000);
      setCurrentTime((t) => {
        const next = t + timeStep;
        if (next >= timeRange.end) {
          setIsPlaying(false);
          return timeRange.end;
        }
        return next;
      });
      animationRef.current = requestAnimationFrame(step);
    };

    animationRef.current = requestAnimationFrame(step);
    return () => cancelAnimationFrame(animationRef.current);
  }, [isPlaying, timeRange]);

  // Mouse wheel zoom/pan
  const handleWheel = useCallback(
    (e: React.WheelEvent) => {
      e.preventDefault();
      if (e.ctrlKey || e.metaKey) {
        // Zoom
        const factor = e.deltaY > 0 ? 0.9 : 1.1;
        setZoom((z) => Math.max(0.1, Math.min(100, z * factor)));
      } else {
        // Pan
        setScrollX((s) => s + e.deltaX + e.deltaY);
      }
    },
    []
  );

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

  const selectAll = () => setSelectedSignals(new Set(signals.map((s) => s.name)));
  const clearSelection = () => setSelectedSignals(new Set());

  return (
    <div className="h-full flex flex-col bg-panel-bg">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2 border-b border-panel-border">
        <span className="text-xs font-semibold text-text-secondary">Waveform Viewer</span>
        <div className="flex items-center gap-1">
          <button
            onClick={() => setZoom((z) => Math.min(z * 1.5, 100))}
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
          onClick={() =>
            setCurrentTime(
              Math.min(currentTime + (timeRange.end - timeRange.start) * 0.05, timeRange.end)
            )
          }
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
        <span className="text-[10px] text-text-muted font-mono whitespace-nowrap">{currentTime}</span>
      </div>

      {/* Signal list and waveform */}
      <div className="flex-1 flex overflow-hidden">
        {/* Signal list */}
        <div className="w-40 border-r border-panel-border overflow-y-auto shrink-0">
          <div className="flex items-center gap-1 px-2 py-1 border-b border-panel-border">
            <button onClick={selectAll} className="text-[10px] text-text-muted hover:text-text-secondary">
              All
            </button>
            <button onClick={clearSelection} className="text-[10px] text-text-muted hover:text-text-secondary">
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
        <div ref={containerRef} className="flex-1 relative overflow-hidden">
          <canvas
            ref={canvasRef}
            width={canvasSize.width}
            height={canvasSize.height}
            className="w-full h-full"
            onWheel={handleWheel}
          />
        </div>
      </div>
    </div>
  );
}
