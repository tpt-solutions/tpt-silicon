use crate::span::{LineIndex, Span};
use miette::{Diagnostic as MietteDiagnostic, SourceSpan};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Diagnostic { message: message.into(), span, help: None }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Render as a human-readable `file:line:col: message` string, with source context.
    pub fn render(&self, source: &str, file: &str) -> String {
        let index = LineIndex::new(source);
        let (line, col) = index.line_col(self.span.start);
        let mut out = format!("error: {}\n  --> {file}:{line}:{col}\n", self.message);
        if let Some(help) = &self.help {
            out.push_str(&format!("  = help: {help}\n"));
        }
        out
    }

    /// Converts into a `miette`-compatible report for pretty terminal rendering
    /// (source snippet with a caret pointing at the offending span).
    pub fn into_report(self, source: &str, file: &str) -> miette::Report {
        miette::Report::new(ParseError {
            message: self.message,
            help: self.help,
            span: (self.span.start as usize, self.span.len().max(1) as usize).into(),
            src: miette::NamedSource::new(file, source.to_string()),
        })
    }
}

#[derive(Debug, Error, MietteDiagnostic)]
#[error("{message}")]
pub struct ParseError {
    message: String,
    #[help]
    help: Option<String>,
    #[label("here")]
    span: SourceSpan,
    #[source_code]
    src: miette::NamedSource<String>,
}

/// Pretty-prints all diagnostics for `source` (from file `file`) to a string
/// using `miette`'s graphical report handler.
pub fn render_all(diagnostics: &[Diagnostic], source: &str, file: &str) -> String {
    let mut out = String::new();
    for diag in diagnostics {
        let report = diag.clone().into_report(source, file);
        out.push_str(&format!("{report:?}"));
    }
    out
}
