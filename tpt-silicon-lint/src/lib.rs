pub mod engine;
pub mod rules;
mod walk;

pub use engine::{lint, Finding, Fix, LintCtx, Rule, Severity};
pub use rules::all_rules;

#[cfg(test)]
mod tests {
    use super::*;

    fn lint_source(src: &str) -> Vec<Finding> {
        let (file, diags) = tpt_silicon_parse::parse(src);
        assert!(diags.is_empty(), "unexpected parse diagnostics: {diags:?}");
        let ctx = LintCtx::new(&file, src, "test.v");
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
    fn flags_blocking_in_always_ff() {
        let src = r#"
            module m(input clk, input a, output reg b);
                always_ff @(posedge clk) begin
                    b = a;
                end
            endmodule
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "blocking-in-always-ff"));
    }

    #[test]
    fn flags_missing_default_case() {
        let src = r#"
            module m(input [1:0] sel, output reg y);
                always @(*) begin
                    case (sel)
                        2'b00: y = 0;
                        2'b01: y = 1;
                    endcase
                end
            endmodule
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "missing-default-case"));
    }

    #[test]
    fn flags_duplicate_port_and_unused_input() {
        let src = r#"
            module m(input a, input a, output y);
                assign y = 1'b0;
            endmodule
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "duplicate-port-name"));
        assert!(has(&findings, "unused-input-port"));
    }

    #[test]
    fn flags_multiple_drivers() {
        let src = r#"
            module m(output y);
                assign y = 1'b0;
                assign y = 1'b1;
            endmodule
        "#;
        let findings = lint_source(src);
        assert!(has(&findings, "multiple-drivers"));
    }

    #[test]
    fn clean_module_has_few_findings() {
        let src = r#"
            module Counter (
                input wire clk,
                input wire rst,
                input wire enable,
                output wire [7:0] count
            );

                reg [7:0] counter;

                always @(posedge clk) begin
                    if (rst) begin
                        counter <= 8'd0;
                    end else if (enable) begin
                        counter <= counter + 8'd1;
                    end
                end

                assign count = counter;

            endmodule
        "#;
        let findings = lint_source(src);
        let errors: Vec<_> = findings.iter().filter(|f| f.severity == Severity::Error).collect();
        assert!(errors.is_empty(), "unexpected error-level findings: {errors:?}");
    }
}

/// AI-enhanced linting: runs standard rules, then optionally queries an AI
/// provider for additional suggestions.
#[cfg(feature = "ai")]
pub fn lint_with_ai(
    src: &str,
    filename: &str,
    provider: &dyn tpt_silicon_ai::AIProvider,
) -> (Vec<Finding>, Vec<tpt_silicon_ai::AnalysisIssue>) {
    let (file, diags) = tpt_silicon_parse::parse(src);
    let ctx = LintCtx::new(&file, src, filename);
    let rules = all_rules();
    let findings = lint(&ctx, &rules);

    let ai_issues = provider.analyze(src).ok().map(|r| r.issues).unwrap_or_default();

    (findings, ai_issues)
}
