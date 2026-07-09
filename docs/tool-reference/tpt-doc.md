# `tpt-doc`

Generates Markdown documentation (signal tables, module hierarchy) from Verilog sources.

## Usage

```sh
tpt-doc src/main.v                      # print Markdown to stdout
tpt-doc -o docs/main.md src/main.v      # write to a file instead
tpt-doc src/*.v                         # document multiple files at once
```
