//! Four-state evaluation semantics for `tpt-silicon-ir`'s structural primitives.

use crate::value::{mask, Value};
use tpt_silicon_ir::{ArithOp, CompareOp, GateOp};

fn bitwise(
    a: &Value,
    b: &Value,
    width: u32,
    f: impl Fn(bool, bool, bool, bool) -> (bool, bool),
) -> Value {
    let a = a.resize(width);
    let b = b.resize(width);
    let mut bits = 0u128;
    let mut unknown = 0u128;
    for i in 0..width {
        let (av, au, _) = a.bit(i);
        let (bv, bu, _) = b.bit(i);
        let (rv, ru) = f(av, au, bv, bu);
        if rv {
            bits |= 1 << i;
        }
        if ru {
            unknown |= 1 << i;
        }
    }
    Value { width, bits, unknown, hiz: 0 }
}

pub fn eval_gate(op: GateOp, inputs: &[Value], width: u32) -> Value {
    match (op, inputs) {
        (GateOp::And, [a, b]) => bitwise(a, b, width, |av, au, bv, bu| {
            if (!au && !av) || (!bu && !bv) {
                (false, false)
            } else if au || bu {
                (false, true)
            } else {
                (av && bv, false)
            }
        }),
        (GateOp::Or, [a, b]) => bitwise(a, b, width, |av, au, bv, bu| {
            if (!au && av) || (!bu && bv) {
                (true, false)
            } else if au || bu {
                (false, true)
            } else {
                (av || bv, false)
            }
        }),
        (GateOp::Xor, [a, b]) => {
            bitwise(
                a,
                b,
                width,
                |av, au, bv, bu| {
                    if au || bu {
                        (false, true)
                    } else {
                        (av ^ bv, false)
                    }
                },
            )
        }
        (GateOp::Nand, [a, b]) => {
            let r = eval_gate(GateOp::And, &[*a, *b], width);
            eval_gate(GateOp::Not, &[r], width)
        }
        (GateOp::Nor, [a, b]) => {
            let r = eval_gate(GateOp::Or, &[*a, *b], width);
            eval_gate(GateOp::Not, &[r], width)
        }
        (GateOp::Xnor, [a, b]) => {
            let r = eval_gate(GateOp::Xor, &[*a, *b], width);
            eval_gate(GateOp::Not, &[r], width)
        }
        (GateOp::Not, [a]) => {
            let a = a.resize(width);
            let mut bits = 0u128;
            let mut unknown = 0u128;
            for i in 0..width {
                let (av, au, _) = a.bit(i);
                if au {
                    unknown |= 1 << i;
                } else if !av {
                    bits |= 1 << i;
                }
            }
            Value { width, bits, unknown, hiz: 0 }
        }
        (GateOp::Buf, [a]) => a.resize(width),
        _ => Value::x(width),
    }
}

pub fn eval_arith(op: ArithOp, a: &Value, b: &Value, width: u32) -> Value {
    if a.has_unknown() || b.has_unknown() {
        return Value::x(width);
    }
    let av = a.resize(width).bits;
    let bv = b.resize(width).bits;
    let raw = match op {
        ArithOp::Add => av.wrapping_add(bv),
        ArithOp::Sub => av.wrapping_sub(bv),
        ArithOp::Mul => av.wrapping_mul(bv),
        ArithOp::Div => {
            if bv == 0 {
                return Value::x(width);
            }
            av.wrapping_div(bv)
        }
        ArithOp::Rem => {
            if bv == 0 {
                return Value::x(width);
            }
            av.wrapping_rem(bv)
        }
        ArithOp::Shl => {
            if bv >= width as u128 {
                0
            } else {
                av.wrapping_shl(bv as u32)
            }
        }
        ArithOp::Shr => {
            if bv >= width as u128 {
                0
            } else {
                av.wrapping_shr(bv as u32)
            }
        }
    };
    Value::from_u128(raw & mask(width), width)
}

pub fn eval_compare(op: CompareOp, a: &Value, b: &Value) -> Value {
    if a.has_unknown() || b.has_unknown() {
        return Value::x(1);
    }
    let w = a.width.max(b.width);
    let av = a.resize(w).bits;
    let bv = b.resize(w).bits;
    let r = match op {
        CompareOp::Eq => av == bv,
        CompareOp::Ne => av != bv,
        CompareOp::Lt => av < bv,
        CompareOp::Gt => av > bv,
        CompareOp::Le => av <= bv,
        CompareOp::Ge => av >= bv,
    };
    Value::from_u128(r as u128, 1)
}

pub fn eval_mux(sel: &Value, inputs: &[Value], width: u32) -> Value {
    if sel.has_unknown() || inputs.is_empty() {
        return Value::x(width);
    }
    let idx = (sel.bits as usize).min(inputs.len() - 1);
    inputs[idx].resize(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn and_with_known_zero_dominates_unknown() {
        let zero = Value::from_u128(0, 1);
        let x = Value::x(1);
        let r = eval_gate(GateOp::And, &[zero, x], 1);
        assert!(!r.has_unknown());
        assert_eq!(r.bits, 0);
    }

    #[test]
    fn or_with_known_one_dominates_unknown() {
        let one = Value::from_u128(1, 1);
        let x = Value::x(1);
        let r = eval_gate(GateOp::Or, &[one, x], 1);
        assert!(!r.has_unknown());
        assert_eq!(r.bits, 1);
    }

    #[test]
    fn arith_propagates_x_on_unknown_operand() {
        let x = Value::x(8);
        let five = Value::from_u128(5, 8);
        let r = eval_arith(ArithOp::Add, &x, &five, 8);
        assert!(r.has_unknown());
    }

    #[test]
    fn mux_selects_input_by_index() {
        let sel = Value::from_u128(1, 1);
        let a = Value::from_u128(10, 8);
        let b = Value::from_u128(20, 8);
        let r = eval_mux(&sel, &[a, b], 8);
        assert_eq!(r.bits, 20);
    }
}
