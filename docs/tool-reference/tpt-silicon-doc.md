# `tpt-silicon-doc`

Generates Markdown documentation (signal tables, module hierarchy) from Verilog sources.

## Usage

```sh
tpt-silicon-doc src/main.v                      # print Markdown to stdout
tpt-silicon-doc -o docs/main.md src/main.v      # write to a file instead
tpt-silicon-doc src/*.v                         # document multiple files at once
```
