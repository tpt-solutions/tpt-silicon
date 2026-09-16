# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Provider-agnostic `AIProvider` trait with `complete`/`analyze`/`generate`, request and
  response types (`CompletionRequest`, `CompletionResponse`, `TokenUsage`,
  `AnalysisResult`), and `ProviderError`.
- Feature-gated blocking clients: `OllamaClient`, `OpenAIClient`, `OpenRouterClient`,
  `AnthropicClient`, and the JSON-RPC `MCPClient`.
- `create_provider` factory driven by `AIConfig`, honouring the enabled switch and
  per-provider cargo features.
- `AIConfig`/`AIFeatures` TOML configuration for the `[ai]` section of `tpt-silicon.toml`.
- Heuristic yield prediction (`predict_yield`, `LayoutFeatures`, `YieldHeatmap`) scoring
  copper density, via density, and edge clearance.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-ai-v0.1.0
