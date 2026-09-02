pub mod engine;
pub mod rules;
mod walk;

pub use engine::{lint, Finding, LintCtx, Rule, Severity};
pub use rules::all_rules;

#[cfg(test)]
mod tests {
    use super::*;

    fn lint_source(src: &str) -> Vec<Finding> {
        let (ast, diags) = tpt_silica_parse::parse(src);
        assert!(diags.is_empty(), "unexpected parse diagnostics: {diags:?}");
        let ctx = LintCtx::new(&ast, src, "test.silica");
        let rules = all_rules();
        lint(&ctx, &rules)
    }

    fn has(findings: &[Finding], rule: &str) -> bool {
        findings.iter().any(|f| f.rule == rule)
    }

    #[test]
    fn all_rules_have_unique_ids() {
        let rules = all_rules();
        let mut ids: Vec<_> = rules.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        let mut deduped = ids.clone();
        deduped.dedup();
        assert_eq!(ids.len(), deduped.len(), "duplicate rule ids found");
        assert!(rules.len() >= 45, "expected roughly 50 rules, found {}", rules.len());
    }

    #[test]
    fn flags_duplicate_port_name() {
        let src = r#"
            module M(
                clk: Clock,
                clk: Clock,
            ) {
            }
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "duplicate-port-name"));
    }

    #[test]
    fn flags_empty_module_body() {
        let src = "module M(clk: Clock) { }";
        let findings = lint_source(src);
        assert!(has(&findings, "empty-module-body"));
    }

    #[test]
    fn flags_unused_variable() {
        let src = r#"
            module M(clk: Clock) {
                let x = Reg<u8>(0);
            }
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "unused-variable"));
    }

    #[test]
    fn flags_write_to_input() {
        let src = r#"
            module M(clk: Clock, data: In<u8>) {
                on clk.rising {
                    data.write(42);
                }
            }
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "write-to-input"));
    }

    #[test]
    fn flags_write_to_clock() {
        let src = r#"
            module M(clk: Clock) {
                on clk.rising {
                    clk.write(1);
                }
            }
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "write-to-clock"));
    }

    #[test]
    fn clean_module_has_few_errors() {
        let src = r#"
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
        "#;
        let findings = lint_source(src);
        let errors: Vec<_> = findings.iter().filter(|f| f.severity == Severity::Error).collect();
        assert!(errors.is_empty(), "unexpected error-level findings: {errors:?}");
    }

    #[test]
    fn flags_trailing_whitespace() {
        let src = "module M(clk: Clock) { }   \n";
        let findings = lint_source(src);
        assert!(has(&findings, "trailing-whitespace"));
    }

    #[test]
    fn flags_todo_comment() {
        let src = "// TODO: fix this\nmodule M(clk: Clock) { }\n";
        let findings = lint_source(src);
        assert!(has(&findings, "todo-comment"));
    }
}
