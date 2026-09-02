//! Semantic Manufacturing Payload (SMP) — RFC-001 §4 Track 1.
//!
//! A SMP is a JSON document a designer uploads to a fab along with the
//! Gerbers. Where Gerbers describe *what* is on each copper layer, the
//! SMP describes *why*: which nets are high-speed and must meet
//! impedance/skew constraints, which polygons are power pours vs.
//! thermal-relief spokes, which components are BGA escape candidates
//! and which are through-hole mounting. A fab that understands SMP can
//! pre-validate its CAM rules *before* a human opens the file, and a
//! real-time shift-left pipeline can run those rules locally while the
//! designer is still routing.
//!
//! Proofs (`tpt-telos` formal verification, RFC-001 §4 Track 2 / §7) are
//! intentionally omitted — the schema carries an `Option<ProofsRef>` so
//! future versions can drop them in without breaking the on-disk format.

pub mod exporter;
pub mod fab;
pub mod rules;
pub mod schema;

pub use exporter::SmpExporter;
pub use fab::{FabApiClient, FabCapability, JlcPcbClient, PcbWayClient};
pub use rules::{ParametricRule, RuleKind};
pub use schema::{SemanticNetlist, Smp, SmpPayload};
