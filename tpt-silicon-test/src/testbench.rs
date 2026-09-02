//! Testbench generation from a module's port interface: a self-contained
//! Verilog testbench that instantiates the DUT, drives a clock, and applies
//! constrained-random stimulus (seeded, so a specific run is reproducible —
//! `spec.txt`'s "regression test management" goal) to every non-clock
//! input. Assertion generation from specifications and functional-coverage
//! (as opposed to the toggle coverage in `coverage.rs`) are future work.

use crate::rng::Rng;
use tpt_silicon_ir::{Module, PortDirection};

pub struct TestbenchOptions {
    pub cycles: u32,
    pub seed: u64,
    pub clock_period: u32,
}

impl Default for TestbenchOptions {
    fn default() -> Self {
        TestbenchOptions { cycles: 20, seed: 1, clock_period: 10 }
    }
}

pub fn generate_verilog_testbench(module: &Module, opts: &TestbenchOptions) -> String {
    let mut out = String::new();
    let tb_name = format!("{}_tb", module.name);
    let half_period = opts.clock_period / 2;

    out.push_str(&format!("module {tb_name};\n\n"));

    let clock_ports: Vec<&str> = module
        .ports
        .iter()
        .filter(|p| {
            p.direction == PortDirection::Input
                && p.ty.width == 1
                && p.name.to_lowercase().contains("clk")
        })
        .map(|p| p.name.as_str())
        .collect();

    for port in &module.ports {
        let decl =
            if port.ty.width > 1 { format!("[{}:0] ", port.ty.width - 1) } else { String::new() };
        match port.direction {
            PortDirection::Input => out.push_str(&format!("    reg {decl}{};\n", port.name)),
            PortDirection::Output | PortDirection::InOut => {
                out.push_str(&format!("    wire {decl}{};\n", port.name))
            }
        }
    }
    out.push('\n');

    out.push_str(&format!("    {} dut (\n", module.name));
    let conns: Vec<String> =
        module.ports.iter().map(|p| format!("        .{0}({0})", p.name)).collect();
    out.push_str(&conns.join(",\n"));
    out.push_str("\n    );\n\n");

    for clk in &clock_ports {
        out.push_str(&format!("    initial {clk} = 0;\n"));
        out.push_str(&format!("    always #{half_period} {clk} = ~{clk};\n"));
    }
    out.push('\n');

    out.push_str("    initial begin\n");
    out.push_str(&format!("        $dumpfile(\"{tb_name}.vcd\");\n"));
    out.push_str(&format!("        $dumpvars(0, {tb_name});\n"));

    let mut rng = Rng::new(opts.seed);
    let stimulus_ports: Vec<&tpt_silicon_ir::Port> = module
        .ports
        .iter()
        .filter(|p| p.direction == PortDirection::Input && !clock_ports.contains(&p.name.as_str()))
        .collect();

    for cycle in 0..opts.cycles {
        for port in &stimulus_ports {
            let bits = rng.next_bits(port.ty.width);
            out.push_str(&format!("        {} = {}'d{};\n", port.name, port.ty.width, bits));
        }
        out.push_str(&format!("        #{};\n", opts.clock_period));
        let _ = cycle;
    }
    out.push_str("        $finish;\n");
    out.push_str("    end\n\n");
    out.push_str("endmodule\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{Port, Ty};

    #[test]
    fn generates_testbench_with_clock_reg_and_stimulus() {
        let mut m = Module::new("Counter");
        m.ports.push(Port {
            name: "clk".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: 0,
        });
        m.ports.push(Port {
            name: "enable".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: 1,
        });
        m.ports.push(Port {
            name: "count".into(),
            direction: PortDirection::Output,
            ty: Ty::uint(8),
            net: 2,
        });

        let tb = generate_verilog_testbench(
            &m,
            &TestbenchOptions { cycles: 3, seed: 7, clock_period: 10 },
        );
        assert!(tb.contains("module Counter_tb"));
        assert!(tb.contains("reg clk"));
        assert!(tb.contains("reg enable"));
        assert!(tb.contains("wire [7:0] count"));
        assert!(tb.contains("Counter dut ("));
        assert!(tb.contains("always #5 clk = ~clk;"));
        assert!(tb.contains("$finish;"));
        // Deterministic given the seed: same seed produces identical output.
        let tb2 = generate_verilog_testbench(
            &m,
            &TestbenchOptions { cycles: 3, seed: 7, clock_period: 10 },
        );
        assert_eq!(tb, tb2);
    }
}
