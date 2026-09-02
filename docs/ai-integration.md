# AI integration

`tpt-silicon-ai` provides a provider-agnostic `AIProvider` trait plus clients for Ollama, OpenAI,
OpenRouter, Anthropic, and MCP (Model Context Protocol) servers. It's entirely optional — every
tool works without it.

## Enabling it

Each provider is behind its own Cargo feature flag on `tpt-silicon-ai` (`tpt-silicon-ai/Cargo.toml`):

```toml
[features]
default = []
ollama = ["ureq"]
openai = ["ureq"]
openrouter = ["ureq"]
anthropic = ["ureq"]
mcp = ["ureq"]
full = ["ollama", "openai", "openrouter", "anthropic", "mcp"]
```

Enable only what you need, e.g. `cargo build --features tpt-silicon-ai/ollama`, or `full` for everything.
With no features enabled, `tpt-silicon-ai` still builds (config parsing works), but no HTTP-backed
provider is available.

## The `AIProvider` trait

Every provider implements the same synchronous interface (see
[`tpt-silicon-ai/src/provider.rs`](../tpt-silicon-ai/src/provider.rs)):

```rust
pub trait AIProvider: Send + Sync {
    fn name(&self) -> &str;
    fn complete(&self, request: &CompletionRequest) -> Result<CompletionResponse, ProviderError>;
    fn analyze(&self, code: &str) -> Result<AnalysisResult, ProviderError>;
    fn generate(&self, spec: &str) -> Result<String, ProviderError>;
}
```

Methods are blocking by design, so the crate stays `async`-free by default — wrap calls in
`tokio::task::spawn_blocking` if you need them off an async runtime.

## Configuration

AI settings live in the project's `tpt-silicon.toml` under `[ai]`. See
[`tpt-silicon.toml.example`](../tpt-silicon.toml.example) for the full, commented reference, or
[Configuration](configuration.md) for a walkthrough of all sections. Summary:

```toml
[ai]
enabled = false            # master switch
type = "ollama"            # ollama | openai | openrouter | anthropic | mcp
endpoint = "http://localhost:11434"
model = "llama3"
# api_key = "sk-..."       # or set the AI_API_KEY environment variable

[ai.features]
code_completion = true
lint_suggestions = true
test_generation = false
documentation = false
waveform_analysis = false
```

`[ai.features]` are independent toggles — enabling AI overall doesn't turn on every feature.
