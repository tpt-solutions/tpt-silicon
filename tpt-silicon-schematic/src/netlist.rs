//! Netlist export — flatten a [`crate::Flattened`] into a TPT IR `Program`.
//!
//! Each unique net name becomes a `Signal`; each component becomes an
//! `Instance` referencing the (synthesised) component module by name. Pin
//! connections translate to `(port_name, NetRef::Net(net_id))` pairs.
//!
//! For now the module name for an instance is the symbol name verbatim; the
//! synthesis pass is responsible for resolving that name to a concrete
//! `tpt-silicon-pdk` cell or to a behavioural sub-module. This keeps the
//! netlist round-trip format-agnostic — both ASIC cells and behavioural
//! sub-circuits flow through the same TPT IR pipeline.

use tpt_silicon_ir::{Module, NetId, NetRef, Port, PortDirection, Program, Signal, SignalKind, Ty};

use crate::Flattened;

pub fn export_program(flat: &Flattened) -> Program {
    let mut program = Program { modules: Vec::new(), top: None };
    if flat.components.is_empty() {
        return program;
    }
    let top_name = format!("schematic_{}", flat.components[0].full_path.replace('/', "_"));
    let mut m = Module::new(&top_name);

    // One signal per net, in stable order matching the flat net list.
    let mut net_index: std::collections::HashMap<String, NetId> = std::collections::HashMap::new();
    for net in &flat.nets {
        let id = m.signals.len() as NetId;
        m.signals.push(Signal {
            name: net.name.clone(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        net_index.insert(net.name.clone(), id);
    }

    // Components become instances; each one needs port connections for its
    // pins, so we also synthesise a per-instance input/output port list on
    // the top module.
    for comp in &flat.components {
        let pin_names: Vec<String> = flat
            .pins
            .iter()
            .filter(|p| {
                p.component.0 as usize
                    == flat
                        .components
                        .iter()
                        .position(|c| c.full_path == comp.full_path)
                        .unwrap_or(0)
            })
            .map(|p| p.pin_name.clone())
            .collect();
        let connections: Vec<(String, NetRef)> = pin_names
            .iter()
            .zip(
                flat.pins
                    .iter()
                    .filter(|p| {
                        p.component.0 as usize
                            == flat
                                .components
                                .iter()
                                .position(|c| c.full_path == comp.full_path)
                                .unwrap_or(0)
                    })
                    .map(|p| {
                        NetRef::Net(*net_index.get(&flat.nets[p.net.0 as usize].name).unwrap_or(&0))
                    }),
            )
            .map(|(n, r)| (n.clone(), r))
            .collect();
        m.body.push(tpt_silicon_ir::IrNode::Instance(tpt_silicon_ir::Instance {
            name: comp.full_path.clone(),
            module: comp.symbol.clone(),
            connections,
        }));
    }

    // Expose the top-level nets as ports on the schematic module so downstream
    // tools see a complete netlist, not a black box.
    for net in &flat.nets {
        if let Some(&id) = net_index.get(&net.name) {
            m.ports.push(Port {
                name: net.name.clone(),
                direction: PortDirection::InOut,
                ty: Ty::bit(),
                net: id,
            });
        }
    }

    program.modules.push(m);
    program.top = Some(top_name);
    program
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlatComponent, FlatNet, FlatPin};

    #[test]
    fn empty_flattened_produces_empty_program() {
        let flat = Flattened::default();
        let p = export_program(&flat);
        assert!(p.modules.is_empty());
        assert!(p.top.is_none());
    }

    #[test]
    fn single_component_becomes_an_instance() {
        let mut flat = Flattened::default();
        let c = flat.add_component(FlatComponent {
            full_path: "R1".into(),
            symbol: "RESISTOR".into(),
            value: "10k".into(),
        });
        let n = flat.add_net(FlatNet { name: "VCC".into() });
        flat.add_pin(FlatPin { component: c, net: n, pin_name: "1".into() });
        flat.add_pin(FlatPin { component: c, net: n, pin_name: "2".into() });
        let p = export_program(&flat);
        assert_eq!(p.modules.len(), 1);
        let m = &p.modules[0];
        assert_eq!(m.signals.len(), 1);
        assert_eq!(m.ports.len(), 1);
        assert_eq!(m.body.len(), 1);
        if let tpt_silicon_ir::IrNode::Instance(i) = &m.body[0] {
            assert_eq!(i.module, "RESISTOR");
            assert_eq!(i.connections.len(), 2);
        } else {
            panic!("expected instance");
        }
    }
}
