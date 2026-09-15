use futures::sink::SinkExt;
use futures::stream::StreamExt;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot, Mutex};
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService};

use crate::commands::build::AppState;
use dashmap::DashMap;
use ropey::Rope;

pub struct LspManager {
    tx: mpsc::UnboundedSender<String>,
    shutdown: Option<oneshot::Sender<()>>,
}

impl LspManager {
    pub fn spawn(app: AppHandle, _state: Arc<AppState>) -> Self {
        let (client_tx, mut server_rx) = mpsc::unbounded_channel::<String>();
        let (server_tx, mut client_rx) = mpsc::unbounded_channel::<String>();
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        // Bridge: server → frontend
        let app_clone = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(msg) = client_rx.recv().await {
                let _ = app_clone.emit("lsp-message", &msg);
            }
        });

        // Duplex for LSP transport
        let (_client_duplex, server_duplex) = tokio::io::duplex(1024 * 1024);
        let (server_reader, server_writer) = tokio::io::split(server_duplex);

        // Forward client messages to server transport
        let mut server_writer = server_writer;
        tauri::async_runtime::spawn(async move {
            while let Some(msg) = server_rx.recv().await {
                let _ = server_writer.write_all(msg.as_bytes()).await;
                let _ = server_writer.flush().await;
            }
        });

        // Create LSP service and split the client socket
        let (service, client_socket) = LspService::new(|client| Backend {
            client,
            documents: DashMap::new(),
            asts: DashMap::new(),
        });
        let service = Arc::new(Mutex::new(service));
        let (mut request_stream, mut response_sink) = client_socket.split();

        // Forward server-initiated requests to the client
        let server_tx_clone = server_tx.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(req) = request_stream.next().await {
                if let Ok(json) = serde_json::to_string(&req) {
                    let frame = format!("Content-Length: {}\r\n\r\n{}", json.len(), json);
                    let _ = server_tx_clone.send(frame);
                }
            }
        });

        // Service loop: read requests, call service, write responses
        let service_clone = service.clone();
        tauri::async_runtime::spawn(async move {
            let mut reader = BufReader::new(server_reader);
            let mut shutdown = shutdown_rx;

            loop {
                tokio::select! {
                    _ = &mut shutdown => break,
                    frame = read_frame(&mut reader) => {
                        match frame {
                            Ok(Some(body)) => {
                                // Try to parse as a request
                                if let Ok(req) = serde_json::from_str::<tower_lsp::jsonrpc::Request>(&body) {
                                    use tower::Service;
                                    let result = {
                                        let mut svc = service_clone.lock().await;
                                        let _ = futures::future::poll_fn(|cx| svc.poll_ready(cx)).await;
                                        svc.call(req).await
                                    };
                                    match result {
                                        Ok(Some(resp)) => {
                                            if let Ok(json) = serde_json::to_string(&resp) {
                                                let frame = format!("Content-Length: {}\r\n\r\n{}", json.len(), json);
                                                let _ = server_tx.send(frame);
                                            }
                                        }
                                        Ok(None) => {} // Notification — no response
                                        Err(e) => eprintln!("LSP service error: {e}"),
                                    }
                                }
                                // Try to parse as a response (client responding to server request)
                                else if let Ok(resp) = serde_json::from_str::<tower_lsp::jsonrpc::Response>(&body) {
                                    let _ = response_sink.send(resp).await;
                                }
                            }
                            Ok(None) => break,
                            Err(e) => {
                                eprintln!("LSP read error: {e}");
                                break;
                            }
                        }
                    }
                }
            }
        });

        Self { tx: client_tx, shutdown: Some(shutdown_tx) }
    }

    pub fn send(&self, message: String) -> Result<(), String> {
        self.tx.send(message).map_err(|e| e.to_string())
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

async fn read_frame(
    reader: &mut BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
) -> Result<Option<String>, std::io::Error> {
    let mut content_length: Option<usize> = None;

    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            return Ok(None);
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(cl) = line.strip_prefix("Content-Length: ") {
            content_length = cl.parse().ok();
        }
    }

    let content_length = content_length.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "Missing Content-Length")
    })?;

    let mut body = vec![0u8; content_length];
    reader.read_exact(&mut body).await?;
    String::from_utf8(body)
        .map(Some)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

struct Backend {
    client: Client,
    documents: DashMap<Url, Rope>,
    asts: DashMap<Url, tpt_silica_parse::ast::Ast>,
}

impl Backend {
    fn get_source(&self, uri: &Url) -> Option<String> {
        self.documents.get(uri).map(|rope| rope.to_string())
    }

    fn position_to_offset(&self, uri: &Url, pos: Position) -> Option<u32> {
        let rope = self.documents.get(uri)?;
        let line = rope.line(pos.line as usize);
        let char_offset = line.char_to_byte(pos.character as usize);
        let line_start = rope.line_to_byte(pos.line as usize);
        Some((line_start + char_offset) as u32)
    }

    fn offset_to_position(&self, uri: &Url, offset: u32) -> Option<Position> {
        let rope = self.documents.get(uri)?;
        let byte = offset as usize;
        let line = rope.byte_to_line(byte);
        let line_start = rope.line_to_byte(line);
        Some(Position::new(line as u32, (byte - line_start) as u32))
    }

    fn span_to_range(&self, uri: &Url, span: tpt_silica_parse::Span) -> Option<Range> {
        let start = self.offset_to_position(uri, span.start)?;
        let end = self.offset_to_position(uri, span.end)?;
        Some(Range::new(start, end))
    }

    fn analyze(&self, uri: &Url) -> Vec<Diagnostic> {
        let source = match self.get_source(uri) {
            Some(s) => s,
            None => return Vec::new(),
        };

        let (ast, parse_diags) = tpt_silica_parse::parse(&source);
        self.asts.insert(uri.clone(), ast.clone());

        let mut diagnostics = Vec::new();

        for d in &parse_diags {
            if let Some(range) = self.span_to_range(uri, d.span) {
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::ERROR),
                    message: d.message.clone(),
                    ..Default::default()
                });
            }
        }

        let ctx = tpt_silica_lint::LintCtx::new(&ast, &source, uri.path());
        let rules = tpt_silica_lint::all_rules();
        let findings = tpt_silica_lint::lint(&ctx, &rules);

        for f in findings {
            if let Some(range) = self.span_to_range(uri, f.span) {
                let severity = match f.severity {
                    tpt_silica_lint::Severity::Error => DiagnosticSeverity::ERROR,
                    tpt_silica_lint::Severity::Warning => DiagnosticSeverity::WARNING,
                    tpt_silica_lint::Severity::Info => DiagnosticSeverity::INFORMATION,
                };
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(severity),
                    message: f.message,
                    code: Some(NumberOrString::String(f.rule.to_string())),
                    ..Default::default()
                });
            }
        }

        diagnostics
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(
        &self,
        _params: InitializeParams,
    ) -> tower_lsp::jsonrpc::Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Options(
                    TextDocumentSyncOptions {
                        open_close: Some(true),
                        change: Some(TextDocumentSyncKind::FULL),
                        ..Default::default()
                    },
                )),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![".".to_string(), ":".to_string()]),
                    ..Default::default()
                }),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "silica-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _params: InitializedParams) {
        self.client.log_message(MessageType::INFO, "Silica LSP initialized").await;
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.text_document.text;
        self.documents.insert(uri.clone(), Rope::from_str(&text));
        let diagnostics = self.analyze(&uri);
        self.client.publish_diagnostics(uri, diagnostics, None).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Some(change) = params.content_changes.into_iter().last() {
            self.documents.insert(uri.clone(), Rope::from_str(&change.text));
        }
        let diagnostics = self.analyze(&uri);
        self.client.publish_diagnostics(uri, diagnostics, None).await;
    }

    async fn did_save(&self, _params: DidSaveTextDocumentParams) {}

    async fn shutdown(&self) -> tower_lsp::jsonrpc::Result<()> {
        Ok(())
    }

    async fn completion(
        &self,
        params: CompletionParams,
    ) -> tower_lsp::jsonrpc::Result<Option<CompletionResponse>> {
        let _uri = &params.text_document_position.text_document.uri;
        let mut items = Vec::new();

        let keywords =
            vec!["module", "enum", "struct", "let", "when", "otherwise", "on", "match", "return"];
        for kw in keywords {
            items.push(CompletionItem {
                label: kw.to_string(),
                kind: Some(CompletionItemKind::KEYWORD),
                ..Default::default()
            });
        }

        let types =
            vec!["u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "Bit", "Clock", "Reset"];
        for ty in types {
            items.push(CompletionItem {
                label: ty.to_string(),
                kind: Some(CompletionItemKind::TYPE_PARAMETER),
                ..Default::default()
            });
        }

        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn hover(&self, params: HoverParams) -> tower_lsp::jsonrpc::Result<Option<Hover>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;

        if let Some(source) = self.get_source(uri) {
            let offset = self.position_to_offset(uri, pos).unwrap_or(0) as usize;
            if let Some(word) = find_word_at_offset(&source, offset) {
                let types = vec![
                    "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "Bit", "Clock", "Reset",
                ];
                for ty in &types {
                    if word == *ty {
                        return Ok(Some(Hover {
                            contents: HoverContents::Markup(MarkupContent {
                                kind: MarkupKind::Markdown,
                                value: format!("**{}** — Silica type", ty),
                            }),
                            range: None,
                        }));
                    }
                }
            }
        }

        Ok(None)
    }

    async fn formatting(
        &self,
        params: DocumentFormattingParams,
    ) -> tower_lsp::jsonrpc::Result<Option<Vec<TextEdit>>> {
        let uri = &params.text_document.uri;
        if let Some(source) = self.get_source(uri) {
            match tpt_silica_fmt::format_source(&source, &tpt_silica_fmt::Config::default()) {
                Ok(formatted) if formatted != source => {
                    let last_line = source.lines().count().saturating_sub(1) as u32;
                    let last_char = source.lines().last().map_or(0, |l| l.len() as u32);
                    Ok(Some(vec![TextEdit {
                        range: Range::new(Position::new(0, 0), Position::new(last_line, last_char)),
                        new_text: formatted,
                    }]))
                }
                _ => Ok(None),
            }
        } else {
            Ok(None)
        }
    }
}

fn find_word_at_offset(source: &str, offset: usize) -> Option<String> {
    if offset >= source.len() {
        return None;
    }

    let chars: Vec<char> = source.chars().collect();
    let byte_offsets: Vec<usize> = source.char_indices().map(|(i, _)| i).collect();

    let char_idx = byte_offsets.binary_search(&offset).unwrap_or_else(|i| i.saturating_sub(1));

    if char_idx >= chars.len() || (!chars[char_idx].is_alphanumeric() && chars[char_idx] != '_') {
        return None;
    }

    let mut start = char_idx;
    let mut end = char_idx;

    while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
        start -= 1;
    }
    while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
        end += 1;
    }

    Some(chars[start..end].iter().collect())
}
