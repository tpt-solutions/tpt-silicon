use serde::Serialize;
use tpt_parse::ast::SourceFile;
use tpt_parse::span::LineIndex;
use tpt_parse::Span;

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
}

/// Everything a rule's check function needs: the parsed AST, the raw source
/// (for text-based style checks that don't need a syntax tree), and the file
/// path (for messages).
pub struct LintCtx<'a> {
    pub file: &'a SourceFile,
    pub source: &'a str,
    pub path: &'a str,
    pub lines: LineIndex,
}

impl<'a> LintCtx<'a> {
    pub fn new(file: &'a SourceFile, source: &'a str, path: &'a str) -> Self {
        LintCtx { file, source, path, lines: LineIndex::new(source) }
    }

    pub fn finding(
        &self,
        rule: &'static str,
        severity: Severity,
        span: Span,
        message: impl Into<String>,
    ) -> Finding {
        let (line, column) = self.lines.line_col(span.start);
        Finding { rule, severity, message: message.into(), line, column, span }
    }
}

pub struct Rule {
    pub id: &'static str,
    pub description: &'static str,
    pub default_severity: Severity,
    pub check: fn(&LintCtx) -> Vec<Finding>,
}

/// Runs every rule in `rules` (or all of [`crate::rules::all_rules`] if
/// `rules` is `None`-filtered by id elsewhere) against `ctx`, returning
/// findings sorted by source position.
pub fn lint(ctx: &LintCtx, rules: &[Rule]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = rules.iter().flat_map(|r| (r.check)(ctx)).collect();
    findings.sort_by_key(|f| (f.span.start, f.rule));
    findings
}
