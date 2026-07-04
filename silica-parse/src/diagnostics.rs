use crate::span::{LineIndex, Span};

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Diagnostic {
            message: message.into(),
            span,
            help: None,
        }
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
}
