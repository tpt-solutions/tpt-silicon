# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-09-17

### Added

- Shared `Field` output type (row-major `Vec<f32>` grid with `get`/`set`, `range()`, and
  `to_pgm()` rendering) plus `SolverError`, so every solver feeds the same heatmap pipeline.
- DC IR-drop solver (`ir_drop::solve_dc`): Gauss-Seidel MNA over a `PowerNet` of rails and
  resistive straps, returning per-rail voltages, worst-case drop, and a drop heatmap.
- 2D finite-difference microstrip impedance solver (`impedance::solve_microstrip`): Laplace
  solve over the cross-section combined with the IPC-2141 analytical Z₀ form, returning
  impedance and a visualisation field.
- Transient 2D thermal-diffusion solver (`thermal::solve`): forward-Euler heat equation with
  rayon-parallel timesteps, `ThermalConfig` convergence controls, and point `HeatSource`s.

[0.1.0]: https://github.com/tpt-solutions/tpt-silicon/releases/tag/tpt-silicon-si-pi-v0.1.0
