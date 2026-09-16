# tpt-silicon-ai

Optional AI integration for tpt-silicon: a provider-agnostic `AIProvider` trait with
blocking clients for Ollama, OpenAI, OpenRouter, Anthropic, and MCP servers, TOML-based
configuration, and a heuristic yield-prediction heatmap. Part of
[`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon).

## What it implements

- **`AIProvider` trait** (`provider` module) — three synchronous operations: `complete`
  (`CompletionRequest` context/prompt/temperature → `CompletionResponse` with `TokenUsage`),
  `analyze` (source code → structured `AnalysisResult` with issues and suggestions), and
  `generate` (natural-language spec → code). All methods are blocking by design ("async-free
  by default", per the trait docs); `ProviderError` covers disabled/unsupported/unavailable/
  HTTP failure cases.
- **Provider clients** (each behind a cargo feature, all on `ureq`):
  - `ollama` — `OllamaClient` against the local `/api/generate` endpoint.
  - `openai` — `OpenAIClient` against `https://api.openai.com/v1/chat/completions`
    (endpoint configurable, API key via Bearer header).
  - `openrouter` — `OpenRouterClient` against `https://openrouter.ai/api/v1` (defaults
    when the endpoint is empty).
  - `anthropic` — `AnthropicClient` against `https://api.anthropic.com/v1/messages`.
  - `mcp` — `MCPClient` speaking JSON-RPC `tools/call` (`completion`/`analyze`/`generate`)
    to an MCP server's `/mcp/v1`.
- **`create_provider`** (`lib.rs`) — builds a `Box<dyn AIProvider>` from an `AIConfig`,
  erroring with `ProviderError::Disabled` when the master switch is off and
  `UnsupportedProvider` when the provider's cargo feature is not enabled.
- **Configuration** (`config` module) — `AIConfig` parsed from the `[ai]` section of
  `tpt-silicon.toml` (`type`, `endpoint`, `model`, optional `api_key`) plus per-feature
  `AIFeatures` toggles (code completion, lint suggestions, test generation, documentation,
  waveform analysis); disabled by default.
- **Yield heatmap** (`yield_heatmap` module) — `predict_yield` computes a per-cell 0.0–1.0
  score from `LayoutFeatures` (copper density both-ends penalty, via density > 5/mm²,
  edge clearance — weighted highest), returned as a `YieldHeatmap` grid for UI overlay.

## Installation

This crate is workspace-internal and **entirely optional** — every TPT tool works without
it. Within the `tpt-silicon` workspace, depend on it by path, enabling only the providers
you want (`ollama`, `openai`, `openrouter`, `anthropic`, `mcp`, or `full`):

```toml
[dependencies]
tpt-silicon-ai = { path = "../tpt-silicon-ai", features = ["ollama"] }
```

## Usage

Exactly what the crate's tests exercise (the HTTP clients are thin — tests cover
construction and config parsing, not network calls):

```rust
use tpt_silicon_ai::{create_provider, AIConfig, LayoutFeatures, predict_yield};

let config = AIConfig::parse(r#"
    enabled = true
    type = "openai"
    endpoint = "https://api.openai.com/v1"
    model = "gpt-4o"
    api_key = "sk-test"

    [features]
    test_generation = true
"#)?;

let provider = create_provider(&config)?; // Box<dyn AIProvider>
println!("provider: {}", provider.name());

// Heuristic yield scoring — no model required:
let features = LayoutFeatures {
    width_mm: 50.0, height_mm: 50.0,
    copper_density: vec![0.5; 16],
    via_density: vec![1.0; 16],
    edge_distance_mm: vec![2.0; 16],
};
let heatmap = predict_yield(&features);
assert!(heatmap.data.iter().all(|&v| v > 0.7));
```

## Position in tpt-silicon

`tpt-silicon-ai` is a leaf in the dependency graph: it has no internal crate dependencies
and nothing depends on it. It is **feature-gated and optional** — tools opt in per-crate
via `features = ["ai"]` or per-provider via `features = ["ollama"]` / `["openai"]` / etc.,
and all tools work without it (per AGENTS.md).

## Scope and limitations

Documented in the source:

- The whole crate is optional and off by default; providers are individually feature-gated,
  and `create_provider` refuses provider types whose feature is not enabled.
- All provider methods are synchronous (blocking) "to keep the crate async-free by default"
  — wrap in `spawn_blocking` if you need async.
- `predict_yield` is explicitly *heuristic* — "no ML model is trained or required"; the API
  is shaped so a real yield-surrogate `AIProvider` can replace it later (module doc
  comment). No HTTP client is exercised in tests.

## Testing

`cargo test -p tpt-silicon-ai` — 15 inline `#[test]` functions covering: disabled-config
error from `create_provider`, TOML config parsing (defaults, feature toggles, API keys),
client construction and naming for Ollama/OpenAI/OpenRouter (including the empty-endpoint
default)/Anthropic/MCP, and the yield heuristic (nominal layouts score high, edge-adjacent
and over-viaed cells score low).

## License

Apache-2.0 — see `LICENSE` in the repository root.
