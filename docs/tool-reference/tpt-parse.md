# `tpt-parse`

A standalone Verilog/SystemVerilog subset parser, mainly useful for inspecting how the shared
`tpt-parse` library (used internally by `tpt-lint`, `tpt-fmt`, `tpt-doc`, etc.) sees a file.

## Usage

```sh
tpt-parse src/main.v
```

Prints the parsed AST (`{:#?}`-formatted) on success, or rendered diagnostics with source spans
on failure.
