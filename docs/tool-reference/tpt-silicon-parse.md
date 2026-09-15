# `tpt-silicon-parse`

A standalone Verilog/SystemVerilog subset parser, mainly useful for inspecting how the shared
`tpt-silicon-parse` library (used internally by `tpt-silicon-lint`, `tpt-silicon-fmt`, `tpt-silicon-doc`, etc.) sees a file.

## Usage

```sh
tpt-silicon-parse src/main.v
```

Prints the parsed AST (`{:#?}`-formatted) on success, or rendered diagnostics with source spans
on failure.
