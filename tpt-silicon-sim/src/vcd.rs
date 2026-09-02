//! Minimal VCD (Value Change Dump) writer for [`crate::Simulator`] traces.

use crate::value::Value;
use std::collections::HashMap;
use std::io::{self, Write};
use tpt_silicon_ir::{Module, NetId};

pub struct VcdWriter<W: Write> {
    out: W,
    ids: Vec<(NetId, String)>,
    last: HashMap<NetId, Value>,
    header_written: bool,
}

impl<W: Write> VcdWriter<W> {
    pub fn new(mut out: W, module: &Module, nets: &[NetId]) -> io::Result<Self> {
        writeln!(out, "$version tpt-silicon-sim 0.1 $end")?;
        writeln!(out, "$timescale 1ns $end")?;
        writeln!(out, "$scope module {} $end", module.name)?;
        let mut ids = Vec::new();
        for (i, &net) in nets.iter().enumerate() {
            let id = vcd_id(i);
            let sig = &module.signals[net as usize];
            writeln!(out, "$var wire {} {} {} $end", sig.ty.width, id, sig.name)?;
            ids.push((net, id));
        }
        writeln!(out, "$upscope $end")?;
        writeln!(out, "$enddefinitions $end")?;
        Ok(VcdWriter { out, ids, last: HashMap::new(), header_written: false })
    }

    fn write_value(&mut self, net: NetId, id: &str, v: Value) -> io::Result<()> {
        if v.width == 1 {
            writeln!(self.out, "{}{}", v.vcd_bits(), id)?;
        } else {
            writeln!(self.out, "b{} {}", v.vcd_bits(), id)?;
        }
        self.last.insert(net, v);
        Ok(())
    }

    /// Dumps every traced signal's current value, marking `time` as the
    /// first timestamp in the file (`$dumpvars` block).
    pub fn dump_initial(&mut self, time: u64, state: &HashMap<NetId, Value>) -> io::Result<()> {
        writeln!(self.out, "#{time}")?;
        writeln!(self.out, "$dumpvars")?;
        let ids = self.ids.clone();
        for (net, id) in ids {
            let v = state.get(&net).copied().unwrap_or(Value::x(0));
            self.write_value(net, &id, v)?;
        }
        writeln!(self.out, "$end")?;
        self.header_written = true;
        Ok(())
    }

    /// Dumps only signals whose value changed since the last dump.
    pub fn dump(&mut self, time: u64, state: &HashMap<NetId, Value>) -> io::Result<()> {
        if !self.header_written {
            return self.dump_initial(time, state);
        }
        let mut wrote_time = false;
        let ids = self.ids.clone();
        for (net, id) in ids {
            let v = state.get(&net).copied().unwrap_or(Value::x(0));
            if self.last.get(&net) != Some(&v) {
                if !wrote_time {
                    writeln!(self.out, "#{time}")?;
                    wrote_time = true;
                }
                self.write_value(net, &id, v)?;
            }
        }
        Ok(())
    }
}

/// Short printable VCD identifiers, generated from the printable ASCII
/// range `!`(33)..`~`(126), matching the convention most VCD writers use.
fn vcd_id(i: usize) -> String {
    const RANGE: u32 = 126 - 33 + 1;
    let mut n = i as u32;
    let mut s = String::new();
    loop {
        s.push(char::from_u32(33 + (n % RANGE)).unwrap());
        n /= RANGE;
        if n == 0 {
            break;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_silicon_ir::{PortDirection, Signal, SignalKind, Ty};

    #[test]
    fn writes_header_and_only_dumps_changed_signals() {
        let mut m = Module::new("M");
        m.signals.push(Signal {
            name: "a".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.signals.push(Signal {
            name: "b".into(),
            kind: SignalKind::Wire,
            ty: Ty::uint(4),
            init: None,
        });
        m.ports.push(tpt_silicon_ir::Port {
            name: "a".into(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: 0,
        });

        let mut buf = Vec::new();
        let mut writer = VcdWriter::new(&mut buf, &m, &[0, 1]).unwrap();
        let mut state = HashMap::new();
        state.insert(0u32, Value::from_u128(1, 1));
        state.insert(1u32, Value::from_u128(5, 4));
        writer.dump(0, &state).unwrap();
        state.insert(0u32, Value::from_u128(0, 1));
        writer.dump(1, &state).unwrap();
        drop(writer);

        let text = String::from_utf8(buf).unwrap();
        assert!(text.contains("$var wire 1"));
        assert!(text.contains("$var wire 4"));
        assert!(text.contains("$dumpvars"));
        assert!(text.contains("#1"));
    }

    #[test]
    fn vcd_ids_are_unique() {
        let ids: Vec<String> = (0..300).map(vcd_id).collect();
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
    }
}
