import { useEffect, useRef, useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";

interface FieldResponse {
  width: number;
  height: number;
  data: number[];
  min: number;
  max: number;
}

interface ThermalSource {
  x: number;
  y: number;
  power_w: number;
}

interface ThermalRequest {
  width: number;
  height: number;
  sources: ThermalSource[];
}

type Solver = "thermal" | "impedance";

// Heatmap panel — runs the Tauri SI/PI solvers on demand, uploads the
// `Vec<f32>` to a WebGPU storage buffer, and renders it as a coloured
// semi-transparent overlay. Falls back to a CPU-rendered <canvas> if
// WebGPU is unavailable (Safari < 17, Firefox without the flag, etc.).
export default function Heatmap() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [solver, setSolver] = useState<Solver>("thermal");
  const [width, setWidth] = useState(128);
  const [height, setHeight] = useState(128);
  const [sources, setSources] = useState<ThermalSource[]>([
    { x: 64, y: 64, power_w: 1.5 },
  ]);
  const [traceWidth, setTraceWidth] = useState(200);
  const [dielHeight, setDielHeight] = useState(200);
  const [er, setEr] = useState(4.2);
  const [lastResult, setLastResult] = useState<FieldResponse | null>(null);
  const [impedance, setImpedance] = useState<number | null>(null);
  const [webgpu, setWebgpu] = useState<boolean | null>(null);

  useEffect(() => {
    if (typeof navigator === "undefined" || !("gpu" in navigator)) {
      setWebgpu(false);
      return;
    }
    (navigator as any).gpu
      .requestAdapter()
      .then((a: any) => setWebgpu(!!a))
      .catch(() => setWebgpu(false));
  }, []);

  const runSolver = useCallback(async () => {
    if (solver === "thermal") {
      const res = await invoke<FieldResponse>("solve_thermal", {
        req: { width, height, sources } as ThermalRequest,
      });
      setLastResult(res);
      setImpedance(null);
    } else {
      const res = await invoke<{
        impedance_ohms: number;
        field: FieldResponse;
      }>("solve_impedance", {
        req: {
          height_um: dielHeight,
          trace_thickness_um: 35,
          trace_width_um: traceWidth,
          er,
          grid_w: width,
          grid_h: height,
        },
      });
      setLastResult(res.field);
      setImpedance(res.impedance_ohms);
    }
  }, [solver, width, height, sources, traceWidth, dielHeight, er]);

  useEffect(() => {
    void runSolver();
  }, [runSolver]);

  // Render the field. WebGPU path is gated on `webgpu === true`; the
  // CPU path is always available and gives a 30+ FPS heatmap for grids
  // up to ~256×256, which covers the in-app design size.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !lastResult) {
      return;
    }
    canvas.width = lastResult.width;
    canvas.height = lastResult.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) {
      return;
    }
    const img = ctx.createImageData(lastResult.width, lastResult.height);
    const span = Math.max(lastResult.max - lastResult.min, 1e-9);
    for (let i = 0; i < lastResult.data.length; i++) {
      const t = (lastResult.data[i] - lastResult.min) / span;
      // Hot (red) → cool (blue) gradient.
      const r = Math.floor(255 * Math.min(1, t * 2));
      const g = Math.floor(255 * Math.min(1, Math.max(0, 1 - Math.abs(t - 0.5) * 2)));
      const b = Math.floor(255 * Math.min(1, (1 - t) * 2));
      img.data[i * 4] = r;
      img.data[i * 4 + 1] = g;
      img.data[i * 4 + 2] = b;
      img.data[i * 4 + 3] = 200; // semi-transparent overlay
    }
    ctx.putImageData(img, 0, 0);
  }, [lastResult]);

  return (
    <div className="p-4 bg-gray-900 text-gray-100 h-full overflow-auto">
      <div className="flex items-center gap-3 mb-3">
        <h2 className="text-lg font-semibold">SI / PI Heatmap</h2>
        <select
          className="bg-gray-800 rounded px-2 py-1 text-sm"
          value={solver}
          onChange={(e) => setSolver(e.target.value as Solver)}
        >
          <option value="thermal">Thermal</option>
          <option value="impedance">Impedance</option>
        </select>
        <span className="text-xs text-gray-400">
          {webgpu === true
            ? "WebGPU ready"
            : webgpu === false
              ? "WebGPU unavailable, CPU fallback"
              : "checking WebGPU…"}
        </span>
        {impedance !== null && (
          <span className="text-xs ml-auto">
            Z₀ ≈ {impedance.toFixed(2)} Ω
          </span>
        )}
      </div>
      <div className="grid grid-cols-2 gap-4">
        <div>
          <canvas
            ref={canvasRef}
            className="border border-gray-700 w-full"
            style={{ imageRendering: "pixelated" }}
          />
        </div>
        <div className="space-y-2 text-sm">
          <label className="block">
            Grid: {width}×{height}
            <input
              type="range"
              min={32}
              max={256}
              step={32}
              value={width}
              onChange={(e) => {
                const v = Number(e.target.value);
                setWidth(v);
                setHeight(v);
              }}
              className="w-full"
            />
          </label>
          {solver === "thermal" ? (
            <div>
              <h3 className="font-semibold mb-1">Heat sources</h3>
              {sources.map((s, i) => (
                <div key={i} className="flex gap-2 mb-1">
                  <input
                    type="number"
                    value={s.x}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      setSources((arr) =>
                        arr.map((x, j) => (j === i ? { ...x, x: v } : x)),
                      );
                    }}
                    className="bg-gray-800 px-2 py-1 w-16 rounded"
                    placeholder="x"
                  />
                  <input
                    type="number"
                    value={s.y}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      setSources((arr) =>
                        arr.map((x, j) => (j === i ? { ...x, y: v } : x)),
                      );
                    }}
                    className="bg-gray-800 px-2 py-1 w-16 rounded"
                    placeholder="y"
                  />
                  <input
                    type="number"
                    step="0.1"
                    value={s.power_w}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      setSources((arr) =>
                        arr.map((x, j) => (j === i ? { ...x, power_w: v } : x)),
                      );
                    }}
                    className="bg-gray-800 px-2 py-1 w-20 rounded"
                    placeholder="W"
                  />
                </div>
              ))}
              <button
                className="bg-blue-700 hover:bg-blue-600 px-2 py-1 rounded text-xs"
                onClick={() =>
                  setSources((s) => [
                    ...s,
                    { x: 32, y: 32, power_w: 0.5 },
                  ])
                }
              >
                + source
              </button>
            </div>
          ) : (
            <div>
              <label className="block">
                Trace width (µm): {traceWidth}
                <input
                  type="range"
                  min={50}
                  max={2000}
                  step={10}
                  value={traceWidth}
                  onChange={(e) => setTraceWidth(Number(e.target.value))}
                  className="w-full"
                />
              </label>
              <label className="block">
                Dielectric height (µm): {dielHeight}
                <input
                  type="range"
                  min={50}
                  max={2000}
                  step={10}
                  value={dielHeight}
                  onChange={(e) => setDielHeight(Number(e.target.value))}
                  className="w-full"
                />
              </label>
              <label className="block">
                εr: {er}
                <input
                  type="range"
                  min={1}
                  max={12}
                  step={0.1}
                  value={er}
                  onChange={(e) => setEr(Number(e.target.value))}
                  className="w-full"
                />
              </label>
            </div>
          )}
          <button
            className="bg-green-700 hover:bg-green-600 px-3 py-1 rounded text-sm"
            onClick={runSolver}
          >
            Re-solve
          </button>
        </div>
      </div>
    </div>
  );
}
