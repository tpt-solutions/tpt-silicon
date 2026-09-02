use dashmap::DashMap;
use ropey::Rope;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer};
use tpt_silica_lint::{all_rules, lint, LintCtx, Severity};
use tpt_silica_parse::ast::*;
use tpt_silica_parse::span::LineIndex;

#[derive(Debug)]
pub struct Backend {
    pub client: Client,
    pub documents: DashMap<Url, Rope>,
    pub asts: DashMap<Url, Ast>,
}

impl Backend {
    pub fn new(client: Client) -> Self {
        Backend { client, documents: DashMap::new(), asts: DashMap::new() }
    }

    pub fn get_source(&self, uri: &Url) -> Option<String> {
        self.documents.get(uri).map(|rope| rope.to_string())
    }

    pub fn get_ast(&self, uri: &Url) -> Option<Ast> {
        self.asts.get(uri).map(|entry| entry.clone())
    }

    pub fn position_to_offset(&self, uri: &Url, pos: Position) -> Option<u32> {
        let rope = self.documents.get(uri)?;
        let line_start = rope.line_to_byte(pos.line as usize);
        let line_text = rope.line(pos.line as usize).to_string();
        let col_bytes: usize = line_text
            .char_indices()
            .take(pos.character as usize)
            .last()
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        Some((line_start + col_bytes) as u32)
    }

    pub fn offset_to_position(&self, uri: &Url, offset: u32) -> Option<Position> {
        let rope = self.documents.get(uri)?;
        let line = rope.byte_to_line(offset as usize);
        let line_start = rope.line_to_byte(line);
        let col_bytes = offset as usize - line_start;
        let line_text = rope.line(line).to_string();
        let mut col_chars = 0;
        let mut byte_pos = 0;
        for ch in line_text.chars() {
            if byte_pos >= col_bytes {
                break;
            }
            byte_pos += ch.len_utf8();
            col_chars += 1;
        }
        Some(Position::new(line as u32, col_chars as u32))
    }

    pub fn span_to_range(&self, uri: &Url, span: tpt_silica_parse::Span) -> Option<Range> {
        let start = self.offset_to_position(uri, span.start)?;
        let end = self.offset_to_position(uri, span.end)?;
        Some(Range::new(start, end))
    }

    pub fn analyze(&self, uri: &Url) -> Vec<Diagnostic> {
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Vec::new(),
        };

        let (ast, parse_diags) = tpt_silica_parse::parse(&source);
        self.asts.insert(uri.clone(), ast.clone());

        let mut diagnostics: Vec<Diagnostic> = parse_diags
            .iter()
            .map(|d| {
                let range = self
                    .span_to_range(uri, d.span)
                    .unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, 0)));
                Diagnostic::new_simple(range, d.message.clone())
            })
            .collect();

        let ctx = LintCtx::new(&ast, &source, uri.path());
        let findings = lint(&ctx, &all_rules());
        for f in &findings {
            let range = self
                .span_to_range(uri, f.span)
                .unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, 0)));
            let severity = match f.severity {
                Severity::Error => DiagnosticSeverity::ERROR,
                Severity::Warning => DiagnosticSeverity::WARNING,
                Severity::Info => DiagnosticSeverity::INFORMATION,
            };
            let mut diag = Diagnostic::new_simple(range, format!("[{}] {}", f.rule, f.message));
            diag.severity = Some(severity);
            diagnostics.push(diag);
        }

        diagnostics
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                completion_provider: Some(CompletionOptions {
                    resolve_provider: Some(false),
                    trigger_characters: Some(vec![
                        ".".to_string(),
                        ":".to_string(),
                        "<".to_string(),
                    ]),
                    ..Default::default()
                }),
                definition_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                references_provider: Some(OneOf::Left(true)),
                document_formatting_provider: Some(OneOf::Left(true)),
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "tpt-silica-ls".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client.log_message(MessageType::INFO, "tpt-silica-ls initialized").await;
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.text_document.text;
        let rope = Rope::from_str(&text);
        self.documents.insert(uri.clone(), rope);
        let diagnostics = self.analyze(&uri);
        self.client.publish_diagnostics(uri, diagnostics, None).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Some(change) = params.content_changes.into_iter().last() {
            let rope = Rope::from_str(&change.text);
            self.documents.insert(uri.clone(), rope);
        }
        let diagnostics = self.analyze(&uri);
        self.client.publish_diagnostics(uri, diagnostics, None).await;
    }

    async fn did_save(&self, _: DidSaveTextDocumentParams) {}

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let uri = &params.text_document_position.text_document.uri;
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Ok(None),
        };

        let ast = match self.get_ast(uri) {
            Some(a) => a,
            None => return Ok(None),
        };

        let line_index = LineIndex::new(&source);
        let (line, _col) = line_index.line_col(
            self.position_to_offset(uri, params.text_document_position.position).unwrap_or(0),
        );

        let line_text: String = source.lines().nth((line - 1) as usize).unwrap_or("").to_string();

        let mut items = Vec::new();

        // Keyword completions
        let keywords = [
            "module",
            "enum",
            "struct",
            "trait",
            "impl",
            "let",
            "on",
            "when",
            "otherwise",
            "match",
            "where",
            "as",
            "true",
            "false",
            "In",
            "Out",
            "InOut",
            "Reg",
            "Wire",
            "Bit",
            "Clock",
            "Reset",
        ];
        for kw in &keywords {
            items.push(CompletionItem::new_simple(kw.to_string(), "keyword".to_string()));
        }

        // Type completions
        let types = ["u8", "u16", "u32", "u64", "u128", "i8", "i16", "i32", "i64", "i128"];
        for ty in &types {
            items.push(CompletionItem::new_simple(ty.to_string(), "type".to_string()));
        }

        // If the line ends with '.', offer member access
        if line_text.trim_end().ends_with('.') {
            let before_dot = line_text.trim_end().trim_end_matches('.');
            if let Some(name) = before_dot.split_whitespace().last() {
                for m in ast.items.iter() {
                    if let Item::Module(module) = m {
                        for port in &module.ports {
                            if port.name == name {
                                items.push(CompletionItem {
                                    label: "read".to_string(),
                                    kind: Some(CompletionItemKind::METHOD),
                                    detail: Some("read value".to_string()),
                                    ..Default::default()
                                });
                                items.push(CompletionItem {
                                    label: "write".to_string(),
                                    kind: Some(CompletionItemKind::METHOD),
                                    detail: Some("write value".to_string()),
                                    ..Default::default()
                                });
                            }
                        }
                    }
                }
            }
        }

        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Ok(None),
        };

        let ast = match self.get_ast(uri) {
            Some(a) => a,
            None => return Ok(None),
        };

        let offset =
            match self.position_to_offset(uri, params.text_document_position_params.position) {
                Some(o) => o as usize,
                None => return Ok(None),
            };

        let before = &source[..offset];
        let ident = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");

        if ident.is_empty() {
            return Ok(None);
        }

        for item in &ast.items {
            match item {
                Item::Module(m) if m.name == ident => {
                    let range = self
                        .span_to_range(uri, m.span)
                        .unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, 0)));
                    return Ok(Some(GotoDefinitionResponse::Scalar(Location::new(
                        uri.clone(),
                        range,
                    ))));
                }
                Item::Module(m) => {
                    for port in &m.ports {
                        if port.name == ident {
                            let range = self.span_to_range(uri, port.span).unwrap_or_else(|| {
                                Range::new(Position::new(0, 0), Position::new(0, 0))
                            });
                            return Ok(Some(GotoDefinitionResponse::Scalar(Location::new(
                                uri.clone(),
                                range,
                            ))));
                        }
                    }
                    for stmt in &m.body {
                        if let Stmt::Let { name, span, .. } = stmt {
                            if name == ident {
                                let range = self.span_to_range(uri, *span).unwrap_or_else(|| {
                                    Range::new(Position::new(0, 0), Position::new(0, 0))
                                });
                                return Ok(Some(GotoDefinitionResponse::Scalar(Location::new(
                                    uri.clone(),
                                    range,
                                ))));
                            }
                        }
                    }
                }
                Item::Enum(e) if e.name == ident => {
                    let range = self
                        .span_to_range(uri, e.span)
                        .unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, 0)));
                    return Ok(Some(GotoDefinitionResponse::Scalar(Location::new(
                        uri.clone(),
                        range,
                    ))));
                }
                Item::Struct(s) if s.name == ident => {
                    let range = self
                        .span_to_range(uri, s.span)
                        .unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, 0)));
                    return Ok(Some(GotoDefinitionResponse::Scalar(Location::new(
                        uri.clone(),
                        range,
                    ))));
                }
                _ => {}
            }
        }

        Ok(None)
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Ok(None),
        };

        let ast = match self.get_ast(uri) {
            Some(a) => a,
            None => return Ok(None),
        };

        let offset =
            match self.position_to_offset(uri, params.text_document_position_params.position) {
                Some(o) => o as usize,
                None => return Ok(None),
            };

        let before = &source[..offset];
        let ident = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");

        if ident.is_empty() {
            return Ok(None);
        }

        for item in &ast.items {
            if let Item::Module(m) = item {
                for port in &m.ports {
                    if port.name == ident {
                        let ty_str = format_type(&port.ty);
                        return Ok(Some(Hover {
                            contents: HoverContents::Scalar(MarkedString::from_markdown(format!(
                                "**{}**: `{}`",
                                port.name, ty_str
                            ))),
                            range: self.span_to_range(uri, port.span),
                        }));
                    }
                }
                for stmt in &m.body {
                    if let Stmt::Let { name, ty, span, .. } = stmt {
                        if name == ident {
                            let ty_str = match ty {
                                Some(t) => format_type(t),
                                None => "_".to_string(),
                            };
                            return Ok(Some(Hover {
                                contents: HoverContents::Scalar(MarkedString::from_markdown(
                                    format!("**{}**: `{}`", name, ty_str),
                                )),
                                range: self.span_to_range(uri, *span),
                            }));
                        }
                    }
                }
            }
        }

        Ok(None)
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        let uri = &params.text_document_position.text_document.uri;
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Ok(None),
        };

        let _ast = match self.get_ast(uri) {
            Some(a) => a,
            None => return Ok(None),
        };

        let offset = match self.position_to_offset(uri, params.text_document_position.position) {
            Some(o) => o as usize,
            None => return Ok(None),
        };

        let before = &source[..offset];
        let ident = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");

        if ident.is_empty() {
            return Ok(None);
        }

        let mut locations = Vec::new();

        for (i, line) in source.lines().enumerate() {
            let mut start = 0;
            while let Some(pos) = line[start..].find(ident) {
                let abs_pos = start + pos;
                let after = &line[abs_pos + ident.len()..];
                let before_start = &line[..abs_pos];
                let char_before = before_start.chars().last();
                let char_after = after.chars().next();

                let is_word_boundary =
                    char_before.map(|c| !c.is_alphanumeric() && c != '_').unwrap_or(true)
                        && char_after.map(|c| !c.is_alphanumeric() && c != '_').unwrap_or(true);

                if is_word_boundary {
                    let range = Range::new(
                        Position::new(i as u32, abs_pos as u32),
                        Position::new(i as u32, (abs_pos + ident.len()) as u32),
                    );
                    locations.push(Location::new(uri.clone(), range));
                }
                start = abs_pos + 1;
            }
        }

        Ok(Some(locations))
    }

    async fn formatting(&self, params: DocumentFormattingParams) -> Result<Option<Vec<TextEdit>>> {
        let uri = &params.text_document.uri;
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Ok(None),
        };

        let config = tpt_silica_fmt::Config::default();
        match tpt_silica_fmt::format_source(&source, &config) {
            Ok(formatted) => {
                if formatted == source {
                    Ok(None)
                } else {
                    let last_line = source.lines().count().saturating_sub(1);
                    let last_col = source.lines().last().map(|l| l.len()).unwrap_or(0);
                    Ok(Some(vec![TextEdit::new(
                        Range::new(
                            Position::new(0, 0),
                            Position::new(last_line as u32, last_col as u32),
                        ),
                        formatted,
                    )]))
                }
            }
            Err(_) => Ok(None),
        }
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let _uri = &params.text_document.uri;
        let diagnostics = &params.context.diagnostics;

        let mut actions = Vec::new();

        for diag in diagnostics {
            if let Some(rule_name) = extract_rule_name(&diag.message) {
                if rule_name == "trailing-whitespace" {
                    actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                        title: "Remove trailing whitespace".to_string(),
                        kind: Some(CodeActionKind::QUICKFIX),
                        diagnostics: Some(vec![diag.clone()]),
                        ..Default::default()
                    }));
                }
            }
        }

        Ok(Some(actions))
    }
}

fn extract_rule_name(message: &str) -> Option<String> {
    if let Some(stripped) = message.strip_prefix('[') {
        stripped.split(']').next().map(|s| s.to_string())
    } else {
        None
    }
}

fn format_type(ty: &TypeExpr) -> String {
    match ty {
        TypeExpr::Bit => "Bit".to_string(),
        TypeExpr::Clock => "Clock".to_string(),
        TypeExpr::Reset => "Reset".to_string(),
        TypeExpr::UInt(w) => format!("u{w}"),
        TypeExpr::IInt(w) => format!("i{w}"),
        TypeExpr::Fixed(hi, lo) => format!("fixed<{hi},{lo}>"),
        TypeExpr::Array(inner, len) => format!("{}[{len:?}]", format_type(inner)),
        TypeExpr::In(t) => format!("In<{}>", format_type(t)),
        TypeExpr::Out(t) => format!("Out<{}>", format_type(t)),
        TypeExpr::InOut(t) => format!("InOut<{}>", format_type(t)),
        TypeExpr::Reg(t) => format!("Reg<{}>", format_type(t)),
        TypeExpr::Wire(t) => format!("Wire<{}>", format_type(t)),
        TypeExpr::Tuple(tys) => {
            let tys_str: Vec<String> = tys.iter().map(format_type).collect();
            format!("({})", tys_str.join(", "))
        }
        TypeExpr::Named(name, _) => name.clone(),
    }
}
