//! Scan pattern generation: good-machine stuck-at-style patterns for an
//! [`ScanInsertion`]'s single clock domain.
//!
//! Each capture vector shifts a stimulus through the chain (`scan_enable`
//! high, `chain_length` shift cycles), then captures one functional cycle
//! (`scan_enable` low with primary inputs applied) and records what the
//! flops captured — computed by running `tpt-silicon-sim` on the scan netlist, so
//! responses are the good-machine expected values. A chain-flush pattern
//! (shift-only, no capture) rounds out the set for chain integrity checks
//! on the tester.
//!
//! Deterministic: zeros, ones, walking ones/zeros through the chain, then
//! `GenerateOptions::random_vectors` seeded pseudo-random fills.

use crate::scan::ScanInsertion;
use crate::DftError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use tpt_silicon_ir::{Edge, IrNode, NetId};
use tpt_silicon_sim::Simulator;

/// One primary-input assignment for the capture cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortValue {
    pub port: String,
    pub bits: u128,
}

/// One capture vector. `stimulus[i]` is the bit loaded into chain cell `i`
/// before the capture; `response[i]` is what cell `i` held after the
/// capture edge on the good machine (`response_unknown[i]` marks bits that
/// were X — the tester treats those as don't-care).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanVector {
    pub stimulus: Vec<bool>,
    pub pi: Vec<PortValue>,
    pub response: Vec<bool>,
    pub response_unknown: Vec<bool>,
}

/// Shift-only chain integrity pattern: `input` bits are fed MSB-first over
/// `cycles` shift cycles; the observed `scan_out` sequence equals `input`
/// delayed by `chain_length` cycles, which the tester checks on-chip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlushPattern {
    pub cycles: usize,
    pub input: Vec<bool>,
}

/// The generated pattern set for one scan chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternSet {
    pub scan_enable: String,
    pub scan_in: String,
    pub scan_out: String,
    pub clock: String,
    pub chain_length: usize,
    pub flush: FlushPattern,
    pub vectors: Vec<ScanVector>,
}

/// Knobs for [`generate_patterns`].
#[derive(Debug, Clone, Copy)]
pub struct GenerateOptions {
    /// Seed for the pseudo-random fills (deterministic per seed).
    pub seed: u64,
    /// Number of random vectors after the deterministic ones.
    pub random_vectors: usize,
}

impl Default for GenerateOptions {
    fn default() -> Self {
        GenerateOptions { seed: 0x5EED, random_vectors: 32 }
    }
}

/// Generate scan patterns for a scan-inserted program.
pub fn generate_patterns(
    insertion: &ScanInsertion,
    options: GenerateOptions,
) -> Result<PatternSet, DftError> {
    if insertion.chains.len() != 1 {
        return Err(DftError::MultipleClockDomains { domains: insertion.chains.len() });
    }
    let chain = &insertion.chains[0];
    if chain.edge != Edge::Rising {
        return Err(DftError::FallingEdgeDomain);
    }
    let top_name = match &insertion.program.top {
        Some(top) => top.clone(),
        None if insertion.program.modules.len() == 1 => insertion.program.modules[0].name.clone(),
        None => return Err(DftError::NoTopModule),
    };
    let module = insertion.program.module(&top_name).ok_or(DftError::TopModuleMissing(top_name))?;

    // Flat, instance-free netlists only — tpt-silicon-sim's documented scope.
    for node in &module.body {
        if let IrNode::Instance(inst) = node {
            return Err(DftError::UnsupportedInstance(inst.name.clone()));
        }
    }

    let clock_net: NetId =
        module.signals.iter().position(|s| s.name == chain.clock).expect("chain clock net exists")
            as NetId;

    // Reset nets get driven to their inactive value and excluded from the
    // randomized PI space (a scan capture with an active reset is useless).
    let mut reset_levels: BTreeSet<NetId> = BTreeSet::new();
    let mut reset_inactive: Vec<(NetId, bool)> = Vec::new();
    for node in &module.body {
        if let IrNode::Register(r) = node {
            if let Some(reset) = &r.reset {
                if reset_levels.insert(reset.signal) {
                    reset_inactive.push((reset.signal, !reset.active_high));
                }
            }
        }
    }

    // Primary inputs: everything driven from outside except the scan,
    // clock, and reset nets.
    let pi_ports: Vec<(String, NetId, u32)> = module
        .ports
        .iter()
        .filter(|p| {
            p.direction == tpt_silicon_ir::PortDirection::Input
                && p.name != chain.scan_enable
                && p.name != chain.scan_in
                && p.net != clock_net
                && !reset_levels.contains(&p.net)
        })
        .map(|p| (p.name.clone(), p.net, module.signals[p.net as usize].ty.width))
        .collect();
    let total_pi_bits: u64 = pi_ports.iter().map(|(_, _, w)| *w as u64).sum();

    let n = chain.cells.len();
    let mut sim = Simulator::new(module.clone());
    for (net, level) in &reset_inactive {
        sim.state.insert(*net, tpt_silicon_sim::Value::from_u128(*level as u128, 1));
    }

    let mut vectors = Vec::new();
    {
        // Scope the &mut sim borrows; each vector runs shift-in → capture → read.
        let mut push_vector = |sim: &mut Simulator, stimulus: Vec<bool>, pi: Vec<PortValue>| {
            vectors.push(run_vector(sim, chain, n, stimulus, pi, &reset_inactive));
        };
        let _ = &mut push_vector;
        // (vectors are built through explicit calls below via push_vector)
        push_vector(&mut sim, vec![false; n], zero_pi(&pi_ports));
        push_vector(&mut sim, vec![true; n], ones_pi(&pi_ports));
        for k in 0..n {
            let mut stimulus = vec![false; n];
            stimulus[k] = true;
            push_vector(&mut sim, stimulus, walking_pi(&pi_ports, total_pi_bits, k, true));
        }
        for k in 0..n {
            let mut stimulus = vec![true; n];
            stimulus[k] = false;
            push_vector(&mut sim, stimulus, walking_pi(&pi_ports, total_pi_bits, k, false));
        }
        let mut rng = Rng::new(options.seed);
        for _ in 0..options.random_vectors {
            let stimulus: Vec<bool> = (0..n).map(|_| rng.next_f32() < 0.5).collect();
            let pi = pi_ports
                .iter()
                .map(|(name, _, width)| PortValue {
                    port: name.clone(),
                    bits: rng.next_u64() as u128 & mask(*width),
                })
                .collect();
            push_vector(&mut sim, stimulus, pi);
        }
    }

    // 4) Chain flush: 0011 repeating, long enough to flush the chain plus
    //    observe a full period of the pattern at scan_out.
    let cycles = 2 * n + 8;
    let flush = FlushPattern { cycles, input: (0..cycles).map(|i| (i / 2) % 2 == 1).collect() };

    Ok(PatternSet {
        scan_enable: chain.scan_enable.clone(),
        scan_in: chain.scan_in.clone(),
        scan_out: chain.scan_out.clone(),
        clock: chain.clock.clone(),
        chain_length: n,
        flush,
        vectors,
    })
}

/// Shift stimulus in, apply PI, capture once, and read the captured state.
fn run_vector(
    sim: &mut Simulator,
    chain: &crate::scan::ScanChain,
    n: usize,
    stimulus: Vec<bool>,
    pi: Vec<PortValue>,
    reset_inactive: &[(NetId, bool)],
) -> ScanVector {
    // Shift-in: bit destined for cell N-1 goes in first (see ScanChain).
    sim.set(&chain.scan_enable, tpt_silicon_sim::Value::from_u128(1, 1));
    for i in 0..n {
        let bit = stimulus[n - 1 - i] as u128;
        sim.set(&chain.scan_in, tpt_silicon_sim::Value::from_u128(bit, 1));
        sim.tick(&chain.clock);
    }

    // Capture one functional cycle.
    sim.set(&chain.scan_enable, tpt_silicon_sim::Value::from_u128(0, 1));
    for value in &pi {
        sim.set_bits(&value.port, value.bits);
    }
    for (net, level) in reset_inactive {
        sim.state.insert(*net, tpt_silicon_sim::Value::from_u128(*level as u128, 1));
    }
    sim.tick(&chain.clock);

    // Read the captured state straight out of the flops (equivalent to
    // what shifts out afterwards, in reverse chain order).
    let mut response = Vec::with_capacity(n);
    let mut response_unknown = Vec::with_capacity(n);
    for cell in &chain.cells {
        let value = sim.state[&cell.flop_net];
        let (bit, unknown, _) = value.bit(0);
        response.push(bit);
        response_unknown.push(unknown);
    }
    ScanVector { stimulus, pi, response, response_unknown }
}

fn zero_pi(pi_ports: &[(String, NetId, u32)]) -> Vec<PortValue> {
    pi_ports.iter().map(|(name, _, _)| PortValue { port: name.clone(), bits: 0 }).collect()
}

fn ones_pi(pi_ports: &[(String, NetId, u32)]) -> Vec<PortValue> {
    pi_ports
        .iter()
        .map(|(name, _, width)| PortValue { port: name.clone(), bits: mask(*width) })
        .collect()
}

/// Walk bit `k` of the concatenated PI space up (set=true) or down.
fn walking_pi(
    pi_ports: &[(String, NetId, u32)],
    total_bits: u64,
    k: usize,
    set: bool,
) -> Vec<PortValue> {
    if total_bits == 0 {
        return Vec::new();
    }
    let target = (k as u64) % total_bits;
    let mut walked = 0u64;
    pi_ports
        .iter()
        .map(|(name, _, width)| {
            let width = *width as u64;
            let mut bits = if set { 0 } else { mask(width as u32) };
            if target >= walked && target < walked + width {
                let local = target - walked;
                if set {
                    bits |= 1 << local;
                } else {
                    bits &= !(1 << local);
                }
            }
            walked += width;
            PortValue { port: name.clone(), bits }
        })
        .collect()
}

fn mask(width: u32) -> u128 {
    if width >= 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    }
}

/// Seeded xorshift64* — the portfolio's no-dependency deterministic RNG.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}
