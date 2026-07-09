# Plugin authoring

`tpt-plugin` defines the trait/registry system used to extend `tpt-synth` (synthesis passes),
`tpt-place` (placement passes), and lint tools (custom rules) without modifying those crates
directly. Source: [`tpt-plugin/src/lib.rs`](../tpt-plugin/src/lib.rs).

## Traits

- **`Pass`** — a transformation on a `tpt_ir::Module` run during `tpt-synth`:
  ```rust
  pub trait Pass: Send + Sync {
      fn name(&self) -> &str;
      fn run(&self, module: &mut Module) -> Result<bool, PluginError>;
  }
  ```
  `run` returns `Ok(true)` if it changed the module. `FnPass::new(name, closure)` wraps a plain
  closure as a `Pass` without defining a new type.

- **`PlacePass`** — a step in the `tpt-place` pipeline, given the module, a mutable `Layout`, and
  the target `&dyn Pdk`:
  ```rust
  pub trait PlacePass: Send + Sync {
      fn name(&self) -> &str;
      fn run(&self, module: &Module, layout: &mut Layout, pdk: &dyn Pdk) -> Result<bool, PluginError>;
  }
  ```

- **`LintRule`** — a custom lint check over raw source text, returning `Finding`s (rule name,
  severity, line/column, message):
  ```rust
  pub trait LintRule: Send + Sync {
      fn name(&self) -> &'static str;
      fn phase(&self) -> &'static str;
      fn run(&self, source: &str) -> Vec<Finding>;
  }
  ```

## Bundling into a plugin

A `Plugin` bundles any number of passes/rules under one id, display name, and version:

```rust
pub trait Plugin: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn version(&self) -> &str;

    fn synth_passes(&self) -> Vec<Box<dyn Pass>> { Vec::new() }
    fn place_passes(&self) -> Vec<Box<dyn PlacePass>> { Vec::new() }
    fn lint_rules(&self) -> Vec<Box<dyn LintRule>> { Vec::new() }
}
```

All three methods have empty default implementations, so a plugin only needs to override the ones
it uses.

## Registering plugins

```rust
let mut registry = PluginRegistry::new();
registry.register(Box::new(MyPlugin));

let passes = registry.synth_passes();   // every registered plugin's synth passes, flattened
let place_passes = registry.place_passes();
let rules = registry.lint_rules();
```

`PluginRegistry::find(id)` looks up a registered plugin by id.

## Built-in example

`tpt-plugin::SpecializedPlugin` (id `"specialized-optimizers"`) bundles four built-in synthesis
passes — a systolic-array pass, a RISC-V decode pass, and two low-power passes (clock gating,
power domains) — as a working example of the pattern. Read
[`tpt-plugin/src/accel_systolic.rs`](../tpt-plugin/src/accel_systolic.rs),
[`tpt-plugin/src/accel_riscv.rs`](../tpt-plugin/src/accel_riscv.rs), and
[`tpt-plugin/src/low_power.rs`](../tpt-plugin/src/low_power.rs) for reference implementations.
