pub mod cts;
pub mod detailed_route;
pub mod floorplan;
pub mod gdsii_out;
pub mod global_place;
pub mod global_route;
pub mod legalize;
pub mod power_grid;

use tpt_silicon_ir::Program;
use tpt_silicon_layout::Layout;
use tpt_silicon_pdk::Pdk;
use tpt_silicon_plugin::PluginRegistry;

#[derive(Debug, thiserror::Error)]
pub enum PlaceError {
    #[error("no cells found in module")]
    NoCells,
    #[error("I/O error: {0}")]
    Io(String),
    #[error("routing failed: {0}")]
    Routing(String),
}

/// Options for the place-and-route pipeline.
pub struct PlaceOptions {
    /// Target utilisation (0.0-1.0).
    pub utilisation: f64,
    /// Clock period in nanoseconds (enables CTS if Some).
    pub clock_period: Option<f64>,
    /// Skip routing (placement only).
    pub no_route: bool,
}

impl Default for PlaceOptions {
    fn default() -> Self {
        Self { utilisation: 0.7, clock_period: None, no_route: false }
    }
}

/// Full place-and-route pipeline: floorplan → global place → legalize → CTS → power grid → route.
pub fn place_and_route(
    program: &Program,
    pdk: &impl Pdk,
    options: &PlaceOptions,
) -> Result<Layout, PlaceError> {
    place_and_route_with_plugins(program, pdk, options, &PluginRegistry::default())
}

/// Full pipeline with plugin placement passes injected after legalization
/// and before routing.
pub fn place_and_route_with_plugins(
    program: &Program,
    pdk: &impl Pdk,
    options: &PlaceOptions,
    registry: &PluginRegistry,
) -> Result<Layout, PlaceError> {
    let module = program.modules.first().ok_or(PlaceError::NoCells)?;

    // 1. Floorplan
    let die = floorplan::compute_die_area(module, pdk, options.utilisation)?;
    let mut layout = Layout::new(&module.name, die, pdk.tech().site_height_nm as i64);

    // 2. Global placement
    global_place::global_place(module, &mut layout, pdk)?;

    // 3. Legalize
    legalize::legalize(module, &mut layout, pdk)?;

    // 4. Plugin passes (e.g. low-power domain insertion, clock gating).
    for pass in registry.place_passes() {
        let _ = pass.run(module, &mut layout, pdk);
    }

    // 5. Clock tree synthesis (if clock_period specified)
    if options.clock_period.is_some() {
        cts::synthesize_clock_tree(module, &mut layout, pdk)?;
    }

    // 6. Power grid
    power_grid::generate_power_grid(&mut layout, pdk)?;

    // 7. Routing
    if !options.no_route {
        global_route::global_route(module, &mut layout, pdk)?;
        detailed_route::detailed_route(module, &mut layout, pdk)?;
    }

    // Update metadata
    layout.update_metadata();

    Ok(layout)
}
