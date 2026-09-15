//! TPT IR: the shared intermediate representation between `tpt-silicon-synth`,
//! `tpt-silicon-sim`, and (eventually) `tpt-silicon-place`. See `spec.txt` §3 for the design
//! rationale.
//!
//! A [`Module`] body mixes two layers of nodes:
//! - **Behavioral** (`Assign`/`Always` over [`Expr`] trees): what an HDL
//!   frontend like `tpt-silica-tptir` emits directly from source.
//! - **Structural/primitive** (`Gate`/`Arith`/`Compare`/`Mux`/`Register`/
//!   `Memory` over [`NetRef`]s): the flat, net-only netlist that
//!   `tpt-silicon-synth`'s elaboration pass lowers behavioral nodes into, and that
//!   `tpt-silicon-place` will eventually consume.
//!
//! `tpt-silicon-sim` can evaluate either layer, so simulation works both directly on
//! frontend output and on synthesized netlists.

mod fabric;
mod hash;
mod module;
mod node;
mod types;

pub use fabric::{FabricConstraints, FabricLink, LogicalType, ProtocolType};
pub use module::{AreaInfo, Metadata, Module, PowerInfo, Program, SourceLocation, TimingInfo};
pub use node::{
    Always, Arith, ArithOp, Assign, CaseArm, Compare, CompareOp, Gate, GateOp, Instance, IrNode,
    MemReadPort, MemWritePort, Memory, Mux, Register, ResetSpec, Stmt,
};
pub use types::{
    BinOp, ConstValue, Edge, Expr, NetId, NetRef, Port, PortDirection, Signal, SignalKind, Ty, UnOp,
};

/// Bumped whenever the on-disk (bincode) shape of [`Program`] changes in a
/// backward-incompatible way. v2 adds the `fabric` field on [`Module`] for
/// protocol-aware routing/DRC.
pub const IR_VERSION: u32 = 2;

#[derive(Debug, thiserror::Error)]
pub enum IrError {
    #[error("serialization failed: {0}")]
    Serialize(#[from] bincode::Error),
    #[error("unsupported TPT IR version {found} (this build supports {supported})")]
    VersionMismatch { found: u32, supported: u32 },
}

/// Serializes a [`Program`] to bincode, prefixed with a version tag so
/// readers can detect incompatible formats before deserializing the body.
pub fn to_bytes(program: &Program) -> Result<Vec<u8>, IrError> {
    let mut out = bincode::serialize(&IR_VERSION)?;
    out.extend(bincode::serialize(program)?);
    Ok(out)
}

pub fn from_bytes(bytes: &[u8]) -> Result<Program, IrError> {
    let version_size = bincode::serialized_size(&IR_VERSION)? as usize;
    if bytes.len() < version_size {
        return Err(IrError::Serialize(Box::new(bincode::ErrorKind::SizeLimit)));
    }
    let version: u32 = bincode::deserialize(&bytes[..version_size])?;
    if version != IR_VERSION {
        return Err(IrError::VersionMismatch { found: version, supported: IR_VERSION });
    }
    Ok(bincode::deserialize(&bytes[version_size..])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dff_module() -> Module {
        let mut m = Module::new("Dff");
        let clk = m.signals.len() as NetId;
        m.signals.push(Signal {
            name: "clk".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(Port {
            name: "clk".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: clk,
        });

        let d = m.signals.len() as NetId;
        m.signals.push(Signal {
            name: "d".into(),
            kind: SignalKind::Wire,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(Port {
            name: "d".into(),
            direction: PortDirection::Input,
            ty: Ty::bit(),
            net: d,
        });

        let q = m.signals.len() as NetId;
        m.signals.push(Signal {
            name: "q".into(),
            kind: SignalKind::Reg,
            ty: Ty::bit(),
            init: None,
        });
        m.ports.push(Port {
            name: "q".into(),
            direction: PortDirection::Output,
            ty: Ty::bit(),
            net: q,
        });

        m.body.push(IrNode::Register(Register {
            output: q,
            data: NetRef::Net(d),
            clock: clk,
            edge: Edge::Rising,
            enable: None,
            reset: None,
            init: None,
        }));
        m
    }

    #[test]
    fn roundtrips_through_bincode_with_version_tag() {
        let program = Program { modules: vec![dff_module()], top: Some("Dff".into()) };
        let bytes = to_bytes(&program).unwrap();
        let back = from_bytes(&bytes).unwrap();
        assert_eq!(program, back);
    }

    #[test]
    fn rejects_mismatched_version() {
        let program = Program { modules: vec![dff_module()], top: Some("Dff".into()) };
        let mut bytes = to_bytes(&program).unwrap();
        // Corrupt the leading version tag (little-endian u32).
        bytes[0] = 0xff;
        bytes[1] = 0xff;
        let err = from_bytes(&bytes).unwrap_err();
        assert!(matches!(err, IrError::VersionMismatch { .. }));
    }

    #[test]
    fn content_hash_is_stable_and_ignores_metadata() {
        let mut a = dff_module();
        let b = a.clone();
        assert_eq!(a.content_hash(), b.content_hash());

        a.metadata.timing = Some(TimingInfo { critical_path_ns: Some(1.23) });
        assert_eq!(a.content_hash(), b.content_hash(), "metadata must not affect content hash");
    }

    #[test]
    fn content_hash_changes_when_body_changes() {
        let mut a = dff_module();
        let b = a.clone();
        a.body.push(IrNode::Gate(Gate {
            op: GateOp::Buf,
            output: 0,
            inputs: vec![NetRef::Net(1)],
        }));
        assert_ne!(a.content_hash(), b.content_hash());
    }
}
