//! Minimal, dependency-free xorshift64* PRNG for reproducible constrained
//! random stimulus (`tpt-silicon-test generate --seed N` always produces the same
//! testbench, matching the "regression test management" goal of being able
//! to re-run a specific failing seed).

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E3779B97F4A7C15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    /// A uniformly-distributed value in `0..(1u128 << width)`, clamped to
    /// `width <= 128`.
    pub fn next_bits(&mut self, width: u32) -> u128 {
        if width == 0 {
            return 0;
        }
        let hi = self.next_u64() as u128;
        let lo = self.next_u64() as u128;
        let v = (hi << 64) | lo;
        if width >= 128 {
            v
        } else {
            v & ((1u128 << width) - 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_is_reproducible() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..20 {
            assert_eq!(a.next_bits(8), b.next_bits(8));
        }
    }

    #[test]
    fn respects_width() {
        let mut r = Rng::new(1);
        for _ in 0..50 {
            assert!(r.next_bits(4) < 16);
        }
    }
}
