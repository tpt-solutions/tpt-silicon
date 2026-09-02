# Configuration

Tools read an optional `tpt-silicon.toml` file from the project root. All fields are optional —
missing values fall back to sensible defaults. Copy
[`tpt-silicon.toml.example`](../tpt-silicon.toml.example) to `tpt-silicon.toml` and edit as
needed; it's the fully-commented reference for every field. This page is a guided tour of its
four sections.

## `[ai]`

Configures the optional AI integration (`tpt-silicon-ai`). Covered in depth in
[AI integration](ai-integration.md); summary:

```toml
[ai]
enabled = false
type = "ollama"                        # ollama | openai | openrouter | anthropic | mcp
endpoint = "http://localhost:11434"
model = "llama3"
# api_key = "sk-..."                   # or set AI_API_KEY

[ai.features]
code_completion = true
lint_suggestions = true
test_generation = false
documentation = false
waveform_analysis = false
```

## `[lint]`

Controls `tpt-silicon-lint` / `tpt-silica-lint`:

```toml
[lint]
# enabled_rules = ["module-naming", "unused-signal", ...]   # restrict to specific rules; omit for all
# [lint.severity]
# "unused-signal" = "Warning"
# "width-mismatch" = "Error"
max_line_length = 0   # 0 = unlimited
```

Run `tpt-silicon-lint --list-rules` (see [tool-reference/tpt-silicon-lint.md](tool-reference/tpt-silicon-lint.md)) to see
every available rule id.

## `[fmt]`

Controls `tpt-silicon-fmt` / `tpt-silica-fmt`:

```toml
[fmt]
indent_width = 4
use_tabs = false
max_line_width = 100
modernize_always = false   # always @*/@(posedge ...) -> always_comb/always_ff
```

## `[build]`

Controls `tpt-silica build`:

```toml
[build]
target = "skywater-130nm"   # supported: "skywater-130nm", "asap7" (more TBD)
optimization = "area"       # supported: "area", "speed", "power"
# backend = "verilog"       # supported: "verilog", "tptir"
```

This is also the `[build]` section written into `Silica.toml` by `tpt-silica new` (see
[Getting started](getting-started.md)) — project-level manifests and the global
`tpt-silicon.toml` share the same `target`/`optimization` vocabulary.
