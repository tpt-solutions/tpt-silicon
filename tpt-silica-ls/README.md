# tpt-silica-ls

![CI](https://github.com/tpt-solutions/tpt-silicon/actions/workflows/ci.yml/badge.svg)

A language-server protocol (LSP) server for Silica source files, built on `tower-lsp` and
tokio. It serves diagnostics, completion, go-to-definition, hover, references, formatting,
and quick-fix code actions over stdio for any LSP-capable editor.

Part of [`tpt-silicon`](https://github.com/tpt-solutions/tpt-silicon) — the interactive,
editor-facing companion to the batch Silica CLI.

## What it implements

- **`Backend`** (`LanguageServer` impl) — an LSP service holding open documents as `Rope`s
  (`documents`) and their parsed ASTs (`asts`), both `DashMap`s keyed by document `Url`.
- **Diagnostics** (`analyze`) — on open/change, re-parses the document and publishes parse
  diagnostics plus the full `tpt-silica-lint` rule set as LSP diagnostics, mapping
  info/warning/error severities through.
- **Coordinate conversion** — `position_to_offset`/`offset_to_position`/`span_to_range`
  bridging LSP UTF-16 positions and `tpt-silica-parse::Span` byte offsets via ropey.
- **Completion** — Silica keywords (`module`, `on`, `when`, `match`, ...), built-in types
  (`u8`–`u128`, `i8`–`i128`), and context-sensitive member access: after a `.`, offers
  `read`/`write` when the receiver names a known port.
- **Go-to-definition** — resolves the identifier under the cursor to modules, enums, structs,
  ports, or `let` bindings within the document's AST.
- **Hover** — shows the type of a port or `let` binding (`**count**: \`u8\``), rendered via
  an internal `format_type`.
- **References** — word-boundary search for the identifier across the current document.
- **Formatting** — full-document formatting through `tpt-silica-fmt::format_source` with the
  default `Config`, returned as a single `TextEdit`.
- **Code actions** — quick-fix actions keyed off lint rule names in diagnostics (e.g.
  "Remove trailing whitespace" for the `trailing-whitespace` rule).

## Installation

This is a workspace-internal crate of the `tpt-silicon` repository; depend on it by path
(it is a binary crate — you normally just run it):

```toml
[dependencies]
tpt-silica-ls = { path = "../tpt-silica-ls" }
```

## Usage

The binary speaks LSP over stdio, so point your editor at it:

```console
$ cargo build -p tpt-silica-ls
$ ./target/debug/tpt-silica-ls        # LSP server on stdin/stdout
```

Editor configuration concept (any client that takes a server command):

```json
{
  "silica-ls": { "command": "tpt-silica-ls", "args": [] }
}
```

Capabilities advertised at `initialize`: full-text sync, completion (trigger characters
`.`, `:`, `<`), definition, hover, references, document formatting, code actions.

## Position in tpt-silicon

The leaf of the Silica tooling side and the only consumer of two sibling support crates: it
combines `tpt-silica-lint`'s rule engine (diagnostics) with `tpt-silica-fmt`'s printer
(formatting), both ultimately over `tpt-silica-parse`'s AST. It does not participate in the
compile pipeline — parse → typecheck → IR → backends — but reuses its first stage.

```text
tpt-silica-parse ─▶ tpt-silica-lint ─┐
tpt-silica-parse ─▶ tpt-silica-fmt ──┴▶ tpt-silica-ls ─▶ editor (LSP over stdio)
```

## Scope and limitations

- Single-document semantic model: definition, hover, and references resolve within the open
  document only (`asts`/`documents` are per-URL with no cross-file symbol index).
- Text sync is `TextDocumentSyncKind::FULL` — the whole buffer is re-parsed and re-linted on
  every change rather than applying incremental edits.
- References is a word-boundary text scan of the current file, not an AST-resolved
  find-references; hover covers ports and `let` bindings.
- Quick-fix code actions exist only for lint rules that opt into the code-action path
  (currently `trailing-whitespace`).

## Testing

`cargo test -p tpt-silica-ls` currently runs no dedicated tests — the crate ships no
`#[cfg(test)]` modules. Its logic is exercised indirectly through the suites of the crates it
embeds (`tpt-silica-parse`, `tpt-silica-lint`, `tpt-silica-fmt`) and through live editor
sessions.

## License

Apache-2.0 — see `LICENSE` in the repository root.
