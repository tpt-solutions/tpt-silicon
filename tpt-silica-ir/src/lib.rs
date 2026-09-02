mod lower;
mod types;

pub use lower::lower;
pub use types::*;

/// Serializes IR to bincode for fast on-disk caching between incremental builds.
pub fn to_bytes(program: &IrProgram) -> Result<Vec<u8>, bincode::Error> {
    bincode::serialize(program)
}

pub fn from_bytes(bytes: &[u8]) -> Result<IrProgram, bincode::Error> {
    bincode::deserialize(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(src: &str) -> IrProgram {
        let (ast, parse_diags) = tpt_silica_parse::parse(src);
        assert_eq!(parse_diags, Vec::new(), "parse errors: {parse_diags:?}");
        let (checked, check_diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(check_diags, Vec::new(), "check errors: {check_diags:?}");
        lower(&checked)
    }

    #[test]
    fn lowers_counter_to_ir() {
        let ir = build(
            r#"
            module Counter(
                clk: Clock,
                rst: Reset,
                enable: In<Bit>,
                count: Out<u8>,
            ) {
                let counter = Reg<u8>(0);

                on clk.rising {
                    when rst.read() {
                        counter.write(0);
                    } otherwise when enable.read() {
                        counter.write(counter.read() + 1);
                    }
                }

                count.write(counter.read());
            }
        "#,
        );
        assert_eq!(ir.modules.len(), 1);
        let m = &ir.modules[0];
        assert_eq!(m.ports.len(), 4);
        assert_eq!(m.signals.len(), 1);
        assert_eq!(m.signals[0].name, "counter");
        assert_eq!(m.signals[0].ty, IrType::UInt(8));
        assert_eq!(m.processes.len(), 1);
        assert_eq!(m.assigns.len(), 1);
        assert_eq!(m.assigns[0].target, "count");
    }

    #[test]
    fn roundtrips_through_bincode() {
        let ir = build(
            r#"
            module M(clk: Clock, a: In<u8>, b: Out<u8>) {
                b.write(a.read());
            }
        "#,
        );
        let bytes = to_bytes(&ir).unwrap();
        let back = from_bytes(&bytes).unwrap();
        assert_eq!(ir.modules.len(), back.modules.len());
        assert_eq!(ir.modules[0].name, back.modules[0].name);
    }

    #[test]
    fn builds_enum_layout_for_data_carrying_variants() {
        let (ast, _) = tpt_silica_parse::parse(
            r#"
            enum State {
                Idle,
                Read(u8),
                Write { addr: u16, data: u32 },
            }
            module M(clk: Clock, s: In<u8>, o: Out<u8>) {
                let state = Reg<State>(State::Idle);
                on clk.rising {
                    match state.read() {
                        State::Idle => { o.write(0); }
                        State::Read(v) => { o.write(v); }
                        State::Write { addr, data } => { o.write(0); }
                    }
                }
            }
        "#,
        );
        let (checked, diags) = tpt_silica_typecheck::check(&ast);
        assert_eq!(diags, Vec::new(), "{diags:?}");
        let ir = lower(&checked);
        let layout = ir.enums.get("State").unwrap();
        // 3 variants -> 2 discriminant bits; payload = max(0, 8, 16+32=48) = 48
        assert_eq!(layout.discriminant_width, 2);
        assert_eq!(layout.payload_width, 48);
        let m = &ir.modules[0];
        assert_eq!(m.processes[0].body.len(), 1);
        assert!(matches!(m.processes[0].body[0], IrStmt::Case { .. }));
    }
}
