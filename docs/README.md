# TPT Silicon + TPT Silica documentation

TPT Silicon + TPT Silica is an open-source EDA (Electronic Design Automation) tool suite: a
hardware description language (**Silica**) that compiles to Verilog-2005 and a native IR, and a
suite of tools (**Silicon**) — lint, format, doc, synthesis, simulation, testbenches, physical
design — that consume that output. A Tauri desktop IDE (`tpt-app`) ties the tools together.

This directory is the full documentation site. The root [`README.md`](../README.md) is the quick
front door; start here for anything deeper.

## Pages

- [Getting started](getting-started.md) — install the toolchain, scaffold a project with
  `tpt-silica new`, run your first build/lint/format.
- [Language guide](language-guide.md) — an overview of the Silica language, linking to the
  authoritative spec.
- [Tool reference](tool-reference/README.md) — one page per Silicon tool binary.
- [Plugin authoring](plugin-authoring.md) — writing custom synthesis passes, placement passes, and
  lint rules with `tpt-silicon-plugin`.
- [AI integration](ai-integration.md) — configuring `tpt-silicon-ai` providers (Ollama, OpenAI,
  OpenRouter, Anthropic, MCP).
- [Deployment](deployment.md) — building release binaries, installing tools, and bundling the
  desktop app.
- [Architecture](architecture.md) — how the crates depend on each other.
- [Configuration](configuration.md) — the `tpt-silicon.toml` project config file.

## Other references

- [`AGENTS.md`](../AGENTS.md) — repo conventions for AI coding agents (also the authoritative
  crate table and dependency chain diagram).
- [`spec.txt`](../spec.txt) — TPT Silicon design spec (source of truth).
- [`verilog.txt`](../verilog.txt) — TPT Silica language spec (source of truth).
- [`tpt-silicon.toml.example`](../tpt-silicon.toml.example) — fully-commented example project
  config.
- [`TODO.md`](../TODO.md) — build progress tracked against the specs, phase by phase.
