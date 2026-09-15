use serde::Serialize;
use tpt_silica_parse::ast::Ast;
use tpt_silica_parse::span::LineIndex;
use tpt_silica_parse::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
    pub line: u32,
    pub column: u32,
    #[serde(skip)]
    pub span: Span,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

/// Everything a rule's check function needs: the parsed AST, the raw source,
/// and the file path for messages.
pub struct LintCtx<'a> {
    pub ast: &'a Ast,
    pub source: &'a str,
    pub path: &'a str,
    pub lines: LineIndex,
}

impl<'a> LintCtx<'a> {
    pub fn new(ast: &'a Ast, source: &'a str, path: &'a str) -> Self {
        LintCtx { ast, source, path, lines: LineIndex::new(source) }
    }

    pub fn finding(
        &self,
        rule: &'static str,
        severity: Severity,
        span: Span,
        message: impl Into<String>,
    ) -> Finding {
        let (line, column) = self.lines.line_col(span.start);
        Finding { rule, severity, message: message.into(), line, column, span, suggestion: None }
    }

    pub fn finding_with_suggestion(
        &self,
        rule: &'static str,
        severity: Severity,
        span: Span,
        message: impl Into<String>,
        suggestion: impl Into<String>,
    ) -> Finding {
        let (line, column) = self.lines.line_col(span.start);
        Finding {
            rule,
            severity,
            message: message.into(),
            line,
            column,
            span,
            suggestion: Some(suggestion.into()),
        }
    }
}

pub struct Rule {
    pub id: &'static str,
    pub description: &'static str,
    pub default_severity: Severity,
    pub check: fn(&LintCtx) -> Vec<Finding>,
}

/// Runs every rule against `ctx`, returning findings sorted by source position.
pub fn lint(ctx: &LintCtx, rules: &[Rule]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = rules.iter().flat_map(|r| (r.check)(ctx)).collect();
    findings.sort_by_key(|f| (f.span.start, f.rule));
    findings
}
