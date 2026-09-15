//! Export targets — what we do with the bundle.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportTarget {
    /// Write the bundle as a zip at `output_path`.
    Zip {
        output_path: String,
    },
    /// Write each file under `output_dir/` mirroring its bundle name.
    Dir {
        output_dir: String,
    },
    /// Future: live API call to a fab house (PCBWay, JLCPCB). Not in 8.1.
    PcbWayExpress,
    JlcPcb,
}
