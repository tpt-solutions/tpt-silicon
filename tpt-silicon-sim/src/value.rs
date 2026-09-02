//! Four-state (0/1/X/Z) bit-vector value, up to 128 bits wide.
//!
//! Every operation maintains the invariant that `bits`/`unknown`/`hiz` are
//! masked to `width` bits; `Z` (high-impedance) is tracked for API
//! completeness per the four-state simulation requirement, but nothing in
//! this phase's primitive set (no tristate buffer node exists yet) ever
//! drives a `Z` bit — it's reserved for `tpt-silicon-place`-era tristate bus
//! modeling.

use tpt_silicon_ir::ConstValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Value {
    pub width: u32,
    pub bits: u128,
    pub unknown: u128,
    pub hiz: u128,
}

pub fn mask(width: u32) -> u128 {
    if width == 0 {
        0
    } else if width >= 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    }
}

impl Value {
    pub fn x(width: u32) -> Self {
        Value { width, bits: 0, unknown: mask(width), hiz: 0 }
    }

    pub fn from_u128(v: u128, width: u32) -> Self {
        Value { width, bits: v & mask(width), unknown: 0, hiz: 0 }
    }

    pub fn from_const(c: &ConstValue) -> Self {
        Value::from_u128(c.value as u128, c.ty.width)
    }

    pub fn has_unknown(&self) -> bool {
        (self.unknown | self.hiz) & mask(self.width) != 0
    }

    pub fn bit(&self, i: u32) -> (bool, bool, bool) {
        ((self.bits >> i) & 1 == 1, (self.unknown >> i) & 1 == 1, (self.hiz >> i) & 1 == 1)
    }

    pub fn slice(&self, hi: u32, lo: u32) -> Value {
        let w = hi - lo + 1;
        Value {
            width: w,
            bits: (self.bits >> lo) & mask(w),
            unknown: (self.unknown >> lo) & mask(w),
            hiz: (self.hiz >> lo) & mask(w),
        }
    }

    /// `items` ordered MSB-first, matching `NetRef::Concat`/Verilog `{a, b}` order.
    pub fn concat(items: &[Value]) -> Value {
        let mut width = 0u32;
        let mut bits = 0u128;
        let mut unknown = 0u128;
        let mut hiz = 0u128;
        for item in items.iter().rev() {
            bits |= item.bits << width;
            unknown |= item.unknown << width;
            hiz |= item.hiz << width;
            width += item.width;
        }
        Value { width, bits, unknown, hiz }
    }

    /// Zero-extends or truncates to `width`, preserving unknown/hiz masks.
    pub fn resize(&self, width: u32) -> Value {
        let m = mask(width);
        Value { width, bits: self.bits & m, unknown: self.unknown & m, hiz: self.hiz & m }
    }

    fn bit_char(&self, i: u32) -> char {
        let (b, u, z) = self.bit(i);
        if z {
            'z'
        } else if u {
            'x'
        } else if b {
            '1'
        } else {
            '0'
        }
    }

    pub fn vcd_bits(&self) -> String {
        (0..self.width).rev().map(|i| self.bit_char(i)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_and_concat_round_trip() {
        let v = Value::from_u128(0b1011_0110, 8);
        let hi = v.slice(7, 4);
        let lo = v.slice(3, 0);
        let joined = Value::concat(&[hi, lo]);
        assert_eq!(joined.bits, v.bits);
        assert_eq!(joined.width, 8);
    }

    #[test]
    fn x_value_reports_unknown() {
        let v = Value::x(4);
        assert!(v.has_unknown());
        assert_eq!(v.vcd_bits(), "xxxx");
    }
}
