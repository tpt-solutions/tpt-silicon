# `tpt-silicon-fmt`

Formats Verilog/SystemVerilog source files.

## Usage

```sh
tpt-silicon-fmt src/main.v                 # print formatted output to stdout
tpt-silicon-fmt --check src/main.v         # exit non-zero if formatting would change the file (CI)
tpt-silicon-fmt --write src/main.v         # format in place
tpt-silicon-fmt --config tpt-silicon-fmt.toml src/main.v
tpt-silicon-fmt --modernize-always src/main.v   # always @* / always @(posedge ...) -> always_comb/always_ff
```

## Git hook

```sh
tpt-silicon-fmt install-git-hook
```

Installs a pre-commit hook that runs `tpt-silicon-fmt --check` on staged Verilog files.
