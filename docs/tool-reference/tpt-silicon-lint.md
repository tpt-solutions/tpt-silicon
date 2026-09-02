# `tpt-silicon-lint`

Lints Verilog/SystemVerilog files against TPT Silicon's 50-rule set (naming, unused signals,
width mismatches, latch inference, and more).

## Usage

```sh
tpt-silicon-lint src/main.v
tpt-silicon-lint --json src/main.v              # machine-readable output, for CI
tpt-silicon-lint --fail-on error src/main.v     # only fail the exit code on `error`-severity findings
tpt-silicon-lint --list-rules                   # print every available rule and exit
```

`--fail-on` defaults to `warning`. Run `tpt-silicon-lint --help` for the full flag list.

Custom rules can be registered via the `tpt-silicon-plugin` crate — see
[Plugin authoring](../plugin-authoring.md).
