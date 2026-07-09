# `tpt-fmt`

Formats Verilog/SystemVerilog source files.

## Usage

```sh
tpt-fmt src/main.v                 # print formatted output to stdout
tpt-fmt --check src/main.v         # exit non-zero if formatting would change the file (CI)
tpt-fmt --write src/main.v         # format in place
tpt-fmt --config tpt-fmt.toml src/main.v
tpt-fmt --modernize-always src/main.v   # always @* / always @(posedge ...) -> always_comb/always_ff
```

## Git hook

```sh
tpt-fmt install-git-hook
```

Installs a pre-commit hook that runs `tpt-fmt --check` on staged Verilog files.
