use crate::ast::*;
use crate::diagnostics::Diagnostic;
use crate::lexer::lex;
use crate::span::Span;
use crate::token::Token;

pub struct Parser {
    tokens: Vec<(Token, Span)>,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
    eof_span: Span,
}

/// Parses `source` into a [`SourceFile`], collecting as many diagnostics as
/// possible rather than stopping at the first error (error recovery via
/// panic-mode synchronization at item/statement boundaries).
pub fn parse(source: &str) -> (SourceFile, Vec<Diagnostic>) {
    let (tokens, lex_errors) = lex(source);
    let eof_span = Span::new(source.len() as u32, source.len() as u32);
    let mut parser = Parser {
        tokens,
        pos: 0,
        diagnostics: lex_errors.into_iter().map(|s| Diagnostic::new("invalid token", s)).collect(),
        eof_span,
    };
    let file = parser.parse_source_file();
    (file, parser.diagnostics)
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos).map(|(t, _)| t)
    }

    fn peek_span(&self) -> Span {
        self.tokens.get(self.pos).map(|(_, s)| *s).unwrap_or(self.eof_span)
    }

    fn prev_span(&self) -> Span {
        if self.pos == 0 {
            self.peek_span()
        } else {
            self.tokens[self.pos - 1].1
        }
    }

    fn at_end(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn error(&mut self, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::new(message, self.peek_span()));
    }

    fn eat(&mut self, tok: &Token) -> bool {
        if self.peek() == Some(tok) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: &Token) -> Span {
        let span = self.peek_span();
        if !self.eat(tok) {
            self.error(format!("expected {tok}, found {}", self.describe_current()));
        }
        span
    }

    fn describe_current(&self) -> String {
        self.peek().map(|t| t.to_string()).unwrap_or_else(|| "end of input".to_string())
    }

    fn expect_ident(&mut self) -> String {
        match self.peek().cloned() {
            Some(Token::Ident(name)) | Some(Token::EscapedIdent(name)) => {
                self.pos += 1;
                name
            }
            _ => {
                self.error(format!("expected identifier, found {}", self.describe_current()));
                String::from("<error>")
            }
        }
    }

    fn recover_to_item_boundary(&mut self) {
        while let Some(tok) = self.peek() {
            match tok {
                Token::Module | Token::Interface | Token::Class => break,
                _ => self.pos += 1,
            }
        }
    }

    fn recover_to_stmt_boundary(&mut self) {
        while let Some(tok) = self.peek() {
            match tok {
                Token::Semi => {
                    self.pos += 1;
                    return;
                }
                Token::End | Token::EndModule | Token::EndCase => return,
                _ => self.pos += 1,
            }
        }
    }

    // ---- Top level ----

    fn parse_source_file(&mut self) -> SourceFile {
        let mut items = Vec::new();
        while !self.at_end() {
            let before = self.pos;
            match self.peek() {
                Some(Token::Module) => items.push(Item::Module(self.parse_module())),
                Some(Token::Interface) => items.push(Item::Interface(self.parse_interface())),
                Some(Token::Class) => items.push(Item::Class(self.parse_class())),
                Some(_) => {
                    self.error(format!("expected item, found {}", self.describe_current()));
                    self.recover_to_item_boundary();
                }
                None => break,
            }
            if self.pos == before {
                self.pos += 1;
            }
        }
        SourceFile { items }
    }

    // ---- Modules ----

    fn parse_module(&mut self) -> Module {
        let start = self.peek_span();
        self.expect(&Token::Module);
        let name = self.expect_ident();
        let params = self.parse_optional_param_port_list();
        let mut ports = if self.eat(&Token::LParen) {
            let ports = self.parse_port_list();
            self.expect(&Token::RParen);
            ports
        } else {
            Vec::new()
        };
        self.expect(&Token::Semi);
        let items = self.parse_module_items_until_end(&mut ports);
        let end = self.expect(&Token::EndModule);
        Module { name, params, ports, items, span: start.to(end) }
    }

    fn parse_interface(&mut self) -> Interface {
        let start = self.peek_span();
        self.expect(&Token::Interface);
        let name = self.expect_ident();
        self.parse_optional_param_port_list();
        let mut ports = if self.eat(&Token::LParen) {
            let ports = self.parse_port_list();
            self.expect(&Token::RParen);
            ports
        } else {
            Vec::new()
        };
        self.expect(&Token::Semi);
        let mut items = Vec::new();
        let mut modports = Vec::new();
        while !matches!(self.peek(), Some(Token::EndInterface) | None) {
            let before = self.pos;
            if matches!(self.peek(), Some(Token::Modport)) {
                modports.push(self.parse_modport());
            } else {
                self.parse_module_item(&mut items, &mut ports);
            }
            if self.pos == before {
                self.pos += 1;
            }
        }
        let end = self.expect(&Token::EndInterface);
        Interface { name, ports, items, modports, span: start.to(end) }
    }

    fn parse_modport(&mut self) -> Modport {
        let start = self.peek_span();
        self.expect(&Token::Modport);
        let name = self.expect_ident();
        self.expect(&Token::LParen);
        let mut signals = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            let dir = self.parse_direction().unwrap_or(Direction::Input);
            loop {
                let sig = self.expect_ident();
                signals.push((dir, sig));
                if !self.eat(&Token::Comma) {
                    break;
                }
                if matches!(
                    self.peek(),
                    Some(Token::Input) | Some(Token::Output) | Some(Token::Inout)
                ) {
                    break;
                }
            }
        }
        let end = self.expect(&Token::RParen);
        self.expect(&Token::Semi);
        Modport { name, signals, span: start.to(end) }
    }

    fn parse_class(&mut self) -> Class {
        let start = self.peek_span();
        self.expect(&Token::Class);
        let name = self.expect_ident();
        let extends = if self.eat(&Token::Extends) { Some(self.expect_ident()) } else { None };
        self.expect(&Token::Semi);
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        while !matches!(self.peek(), Some(Token::EndClass) | None) {
            let before = self.pos;
            match self.peek() {
                Some(Token::Function) => methods.push(self.parse_function()),
                _ => {
                    let fstart = self.peek_span();
                    let ty = self.parse_data_type();
                    let fname = self.expect_ident();
                    let end = self.expect(&Token::Semi);
                    fields.push(ClassField { name: fname, ty, span: fstart.to(end) });
                }
            }
            if self.pos == before {
                self.pos += 1;
            }
        }
        let end = self.expect(&Token::EndClass);
        Class { name, extends, fields, methods, span: start.to(end) }
    }

    /// `#(parameter ... , parameter ...)` parameter port list on a module/interface header.
    fn parse_optional_param_port_list(&mut self) -> Vec<ParamDecl> {
        if !self.eat(&Token::Hash) {
            return Vec::new();
        }
        self.expect(&Token::LParen);
        let mut params = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            self.eat(&Token::Parameter);
            let _ty = self.parse_optional_range_only_type();
            loop {
                let pstart = self.peek_span();
                let name = self.expect_ident();
                let default = if self.eat(&Token::Eq) { Some(self.parse_expr()) } else { None };
                params.push(ParamDecl { name, default, is_local: false, span: pstart });
                if !self.eat(&Token::Comma) {
                    break;
                }
                if matches!(self.peek(), Some(Token::Parameter)) {
                    break;
                }
            }
        }
        self.expect(&Token::RParen);
        params
    }

    /// Consumes an optional `signed`/range prefix used before a parameter name
    /// (the type itself is not currently tracked on `ParamDecl`).
    fn parse_optional_range_only_type(&mut self) -> DataType {
        let mut ty = DataType::implicit();
        self.eat(&Token::Signed);
        if matches!(self.peek(), Some(Token::LBracket)) {
            ty.range = self.parse_range();
        }
        ty
    }

    // ---- Ports ----

    fn parse_direction(&mut self) -> Option<Direction> {
        match self.peek() {
            Some(Token::Input) => {
                self.pos += 1;
                Some(Direction::Input)
            }
            Some(Token::Output) => {
                self.pos += 1;
                Some(Direction::Output)
            }
            Some(Token::Inout) => {
                self.pos += 1;
                Some(Direction::Inout)
            }
            _ => None,
        }
    }

    fn parse_net_kind(&mut self) -> Option<NetKind> {
        let kind = match self.peek() {
            Some(Token::Wire) => NetKind::Wire,
            Some(Token::Reg) => NetKind::Reg,
            Some(Token::Logic) => NetKind::Logic,
            Some(Token::Integer) | Some(Token::Int) => NetKind::Integer,
            Some(Token::Bit) => NetKind::Bit,
            _ => return None,
        };
        self.pos += 1;
        Some(kind)
    }

    fn parse_data_type(&mut self) -> DataType {
        let kind = self.parse_net_kind().unwrap_or(NetKind::Implicit);
        let signed = self.eat(&Token::Signed);
        if !signed {
            self.eat(&Token::Unsigned);
        }
        let range =
            if matches!(self.peek(), Some(Token::LBracket)) { self.parse_range() } else { None };
        DataType { kind, signed, range }
    }

    fn parse_range(&mut self) -> Option<(Expr, Expr)> {
        self.expect(&Token::LBracket);
        let msb = self.parse_expr();
        self.expect(&Token::Colon);
        let lsb = self.parse_expr();
        self.expect(&Token::RBracket);
        Some((msb, lsb))
    }

    fn parse_unpacked_dims(&mut self) -> Vec<(Expr, Expr)> {
        let mut dims = Vec::new();
        while matches!(self.peek(), Some(Token::LBracket)) {
            self.pos += 1;
            let lo = self.parse_expr();
            let hi = if self.eat(&Token::Colon) { self.parse_expr() } else { lo.clone() };
            self.expect(&Token::RBracket);
            dims.push((lo, hi));
        }
        dims
    }

    /// Parses the ANSI or non-ANSI port name list inside `module foo( ... )`.
    fn parse_port_list(&mut self) -> Vec<PortDecl> {
        let mut ports = Vec::new();
        let mut last_dir = Direction::Input;
        let mut last_ty = DataType::implicit();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            let start = self.peek_span();
            if let Some(dir) = self.parse_direction() {
                last_dir = dir;
                last_ty = self.parse_data_type();
            } else if matches!(
                self.peek(),
                Some(Token::Wire)
                    | Some(Token::Logic)
                    | Some(Token::Reg)
                    | Some(Token::Integer)
                    | Some(Token::Int)
                    | Some(Token::Bit)
            ) {
                last_ty = self.parse_data_type();
            }
            let name = self.expect_ident();
            let unpacked_dims = self.parse_unpacked_dims();
            ports.push(PortDecl {
                name,
                direction: last_dir,
                ty: last_ty.clone(),
                unpacked_dims,
                span: start.to(self.prev_span()),
            });
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        ports
    }

    // ---- Module items ----

    fn parse_module_items_until_end(&mut self, ports: &mut [PortDecl]) -> Vec<ModuleItem> {
        let mut items = Vec::new();
        while !matches!(self.peek(), Some(Token::EndModule) | None) {
            let before = self.pos;
            self.parse_module_item(&mut items, ports);
            if self.pos == before {
                self.pos += 1;
            }
        }
        items
    }

    fn parse_module_item(&mut self, items: &mut Vec<ModuleItem>, ports: &mut [PortDecl]) {
        match self.peek() {
            Some(Token::Input) | Some(Token::Output) | Some(Token::Inout) => {
                self.parse_non_ansi_port_decl(ports);
            }
            Some(Token::Wire) | Some(Token::Reg) | Some(Token::Logic) | Some(Token::Integer)
            | Some(Token::Int) | Some(Token::Bit) => {
                items.push(ModuleItem::NetDecl(self.parse_net_decl()));
            }
            Some(Token::Parameter) | Some(Token::LocalParam) => {
                items.push(ModuleItem::Param(self.parse_param_decl()));
            }
            Some(Token::Assign) => {
                items.push(ModuleItem::ContinuousAssign(self.parse_continuous_assign()))
            }
            Some(Token::Always)
            | Some(Token::AlwaysComb)
            | Some(Token::AlwaysFF)
            | Some(Token::AlwaysLatch) => {
                items.push(ModuleItem::AlwaysBlock(self.parse_always_block()));
            }
            Some(Token::Initial) => {
                self.pos += 1;
                let body = self.parse_statement();
                items.push(ModuleItem::InitialBlock(body));
            }
            Some(Token::Final) => {
                self.pos += 1;
                let body = self.parse_statement();
                items.push(ModuleItem::FinalBlock(body));
            }
            Some(Token::Generate) => {
                self.pos += 1;
                let mut inner_ports = Vec::new();
                let inner = self.parse_module_items_until(&Token::EndGenerate, &mut inner_ports);
                self.expect(&Token::EndGenerate);
                items.push(ModuleItem::GenerateBlock(inner));
            }
            Some(Token::If) => items.push(ModuleItem::GenerateIf(self.parse_generate_if())),
            Some(Token::For) => items.push(ModuleItem::GenerateFor(self.parse_generate_for())),
            Some(Token::Function) => items.push(ModuleItem::Function(self.parse_function())),
            Some(Token::Task) => items.push(ModuleItem::Task(self.parse_task())),
            Some(Token::Genvar) => items.push(self.parse_genvar_decl()),
            Some(Token::Typedef) => items.push(self.parse_typedef()),
            Some(Token::Assert) | Some(Token::Assume) | Some(Token::Cover) => {
                items.push(ModuleItem::Assertion(self.parse_assertion(false)));
            }
            Some(Token::Semi) => {
                self.pos += 1;
            }
            Some(Token::Ident(_)) => items.push(ModuleItem::Instance(self.parse_instance())),
            Some(_) => {
                self.error(format!("expected module item, found {}", self.describe_current()));
                self.recover_to_stmt_boundary();
            }
            None => {}
        }
    }

    fn parse_module_items_until(
        &mut self,
        stop: &Token,
        ports: &mut [PortDecl],
    ) -> Vec<ModuleItem> {
        let mut items = Vec::new();
        while self.peek() != Some(stop) && !self.at_end() {
            let before = self.pos;
            self.parse_module_item(&mut items, ports);
            if self.pos == before {
                self.pos += 1;
            }
        }
        items
    }

    /// Non-ANSI style: `input [7:0] foo;` inside the body, matching an already
    /// declared bare port name and filling in its direction/type.
    fn parse_non_ansi_port_decl(&mut self, ports: &mut [PortDecl]) {
        let start = self.peek_span();
        let dir = match self.parse_direction() {
            Some(d) => d,
            None => {
                self.error(format!(
                    "expected direction (input/output/inout), found {}",
                    self.describe_current()
                ));
                Direction::Input
            }
        };
        let ty = self.parse_data_type();
        loop {
            let name = self.expect_ident();
            if let Some(p) = ports.iter_mut().find(|p| p.name == name) {
                p.direction = dir;
                p.ty = ty.clone();
                p.span = p.span.to(start.to(self.prev_span()));
            }
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        self.expect(&Token::Semi);
    }

    fn parse_net_decl(&mut self) -> NetDecl {
        let start = self.peek_span();
        let ty = self.parse_data_type();
        let mut names = Vec::new();
        loop {
            let name = self.expect_ident();
            let dims = self.parse_unpacked_dims();
            let init = if self.eat(&Token::Eq) { Some(self.parse_expr()) } else { None };
            names.push((name, dims, init));
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        let end = self.expect(&Token::Semi);
        NetDecl { kind: ty.kind, ty, names, span: start.to(end) }
    }

    fn parse_param_decl(&mut self) -> ParamDecl {
        let start = self.peek_span();
        let is_local = matches!(self.peek(), Some(Token::LocalParam));
        self.pos += 1; // `parameter` or `localparam`
        self.parse_optional_range_only_type();
        let name = self.expect_ident();
        let default = if self.eat(&Token::Eq) { Some(self.parse_expr()) } else { None };
        // Additional comma-separated params on the same statement collapse to
        // separate declarations; parse and discard the rest into diagnostics-free items.
        while self.eat(&Token::Comma) {
            self.expect_ident();
            if self.eat(&Token::Eq) {
                self.parse_expr();
            }
        }
        let end = self.expect(&Token::Semi);
        ParamDecl { name, default, is_local, span: start.to(end) }
    }

    fn parse_continuous_assign(&mut self) -> Assign {
        let start = self.peek_span();
        self.expect(&Token::Assign);
        let lhs = self.parse_expr();
        self.expect(&Token::Eq);
        let rhs = self.parse_expr();
        let end = self.expect(&Token::Semi);
        Assign { lhs, rhs, span: start.to(end) }
    }

    fn parse_always_block(&mut self) -> AlwaysBlock {
        let start = self.peek_span();
        let kind = match self.peek() {
            Some(Token::Always) => AlwaysKind::Always,
            Some(Token::AlwaysComb) => AlwaysKind::AlwaysComb,
            Some(Token::AlwaysFF) => AlwaysKind::AlwaysFF,
            Some(Token::AlwaysLatch) => AlwaysKind::AlwaysLatch,
            _ => AlwaysKind::Always,
        };
        self.pos += 1;
        let sensitivity = if matches!(self.peek(), Some(Token::At)) {
            self.parse_sensitivity()
        } else {
            Sensitivity::None
        };
        let body = self.parse_statement();
        let span = start.to(body.span());
        AlwaysBlock { kind, sensitivity, body, span }
    }

    fn parse_sensitivity(&mut self) -> Sensitivity {
        self.expect(&Token::At);
        if self.eat(&Token::Star) {
            return Sensitivity::Star;
        }
        self.expect(&Token::LParen);
        if self.eat(&Token::Star) {
            self.expect(&Token::RParen);
            return Sensitivity::Star;
        }
        let mut items = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            let edge = match self.peek() {
                Some(Token::Posedge) => {
                    self.pos += 1;
                    Some(Edge::Posedge)
                }
                Some(Token::Negedge) => {
                    self.pos += 1;
                    Some(Edge::Negedge)
                }
                _ => None,
            };
            let expr = self.parse_expr();
            items.push(SensItem { edge, expr });
            // `or` is lexed as an identifier; treat it (and `,`) as a separator.
            if matches!(self.peek(), Some(Token::Ident(s)) if s == "or") {
                self.pos += 1;
                continue;
            }
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        self.expect(&Token::RParen);
        Sensitivity::List(items)
    }

    fn parse_instance(&mut self) -> Instance {
        let start = self.peek_span();
        let module_name = self.expect_ident();
        let param_overrides = if self.eat(&Token::Hash) {
            self.expect(&Token::LParen);
            let mut overrides = Vec::new();
            while !matches!(self.peek(), Some(Token::RParen) | None) {
                if self.eat(&Token::Dot) {
                    let name = self.expect_ident();
                    self.expect(&Token::LParen);
                    let value = self.parse_expr();
                    self.expect(&Token::RParen);
                    overrides.push((Some(name), value));
                } else {
                    overrides.push((None, self.parse_expr()));
                }
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
            self.expect(&Token::RParen);
            overrides
        } else {
            Vec::new()
        };
        let mut instances = Vec::new();
        loop {
            let istart = self.peek_span();
            let instance_name = self.expect_ident();
            // Optional unpacked dims on the instance array (rare); skip if present.
            let _ = self.parse_unpacked_dims();
            self.expect(&Token::LParen);
            let mut connections = Vec::new();
            while !matches!(self.peek(), Some(Token::RParen) | None) {
                if self.eat(&Token::Dot) {
                    let name = self.expect_ident();
                    self.expect(&Token::LParen);
                    let value = if matches!(self.peek(), Some(Token::RParen)) {
                        None
                    } else {
                        Some(self.parse_expr())
                    };
                    self.expect(&Token::RParen);
                    connections.push((Some(name), value));
                } else {
                    connections.push((None, Some(self.parse_expr())));
                }
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
            let end = self.expect(&Token::RParen);
            instances.push(InstanceItem { instance_name, connections, span: istart.to(end) });
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        let end = self.expect(&Token::Semi);
        Instance { module_name, param_overrides, instances, span: start.to(end) }
    }

    fn parse_generate_if(&mut self) -> GenerateIf {
        let start = self.peek_span();
        self.expect(&Token::If);
        self.expect(&Token::LParen);
        let cond = self.parse_expr();
        self.expect(&Token::RParen);
        let then_branch = self.parse_generate_body();
        let else_branch = if self.eat(&Token::Else) {
            if matches!(self.peek(), Some(Token::If)) {
                let nested = self.parse_generate_if();
                Some(vec![ModuleItem::GenerateIf(nested)])
            } else {
                Some(self.parse_generate_body())
            }
        } else {
            None
        };
        GenerateIf { cond, span: start.to(self.prev_span()), then_branch, else_branch }
    }

    fn parse_generate_for(&mut self) -> GenerateFor {
        let start = self.peek_span();
        self.expect(&Token::For);
        self.expect(&Token::LParen);
        self.eat(&Token::Genvar);
        let var = self.expect_ident();
        self.expect(&Token::Eq);
        let init = self.parse_expr();
        self.expect(&Token::Semi);
        let cond = self.parse_expr();
        self.expect(&Token::Semi);
        let step = self.parse_stmt_no_semi();
        self.expect(&Token::RParen);
        let block_name = if self.eat(&Token::Colon) { Some(self.expect_ident()) } else { None };
        let body = self.parse_generate_body();
        GenerateFor { var, init, cond, step, block_name, body, span: start.to(self.prev_span()) }
    }

    fn parse_generate_body(&mut self) -> Vec<ModuleItem> {
        let mut ports = Vec::new();
        if self.eat(&Token::Begin) {
            if self.eat(&Token::Colon) {
                self.expect_ident();
            }
            let items = self.parse_module_items_until(&Token::End, &mut ports);
            self.expect(&Token::End);
            items
        } else {
            let mut items = Vec::new();
            self.parse_module_item(&mut items, &mut ports);
            items
        }
    }

    fn parse_function(&mut self) -> Function {
        let start = self.peek_span();
        self.expect(&Token::Function);
        self.eat(&Token::Automatic);
        let return_ty = if matches!(self.peek(), Some(Token::Void)) {
            self.pos += 1;
            DataType::implicit()
        } else {
            self.parse_data_type()
        };
        let name = self.expect_ident();
        let mut ports = Vec::new();
        if self.eat(&Token::LParen) {
            ports = self.parse_port_list();
            self.expect(&Token::RParen);
        }
        self.expect(&Token::Semi);
        // Local variable declarations before the body statements.
        let mut stmts = Vec::new();
        while matches!(
            self.peek(),
            Some(Token::Reg)
                | Some(Token::Logic)
                | Some(Token::Integer)
                | Some(Token::Int)
                | Some(Token::Bit)
        ) {
            let decl = self.parse_net_decl();
            stmts.push(Statement::VarDecl { span: decl.span, decl });
        }
        while !matches!(self.peek(), Some(Token::EndFunction) | None) {
            let before = self.pos;
            stmts.push(self.parse_statement());
            if self.pos == before {
                self.pos += 1;
            }
        }
        let end = self.expect(&Token::EndFunction);
        Function {
            name,
            return_ty,
            ports,
            body: Statement::Block(stmts, start.to(end)),
            span: start.to(end),
        }
    }

    fn parse_task(&mut self) -> Task {
        let start = self.peek_span();
        self.expect(&Token::Task);
        self.eat(&Token::Automatic);
        let name = self.expect_ident();
        let mut ports = Vec::new();
        if self.eat(&Token::LParen) {
            ports = self.parse_port_list();
            self.expect(&Token::RParen);
        }
        self.expect(&Token::Semi);
        let mut stmts = Vec::new();
        while !matches!(self.peek(), Some(Token::EndTask) | None) {
            let before = self.pos;
            stmts.push(self.parse_statement());
            if self.pos == before {
                self.pos += 1;
            }
        }
        let end = self.expect(&Token::EndTask);
        Task { name, ports, body: Statement::Block(stmts, start.to(end)), span: start.to(end) }
    }

    fn parse_genvar_decl(&mut self) -> ModuleItem {
        self.expect(&Token::Genvar);
        let mut names = vec![self.expect_ident()];
        while self.eat(&Token::Comma) {
            names.push(self.expect_ident());
        }
        self.expect(&Token::Semi);
        ModuleItem::Genvar(names)
    }

    fn parse_typedef(&mut self) -> ModuleItem {
        let start = self.peek_span();
        self.expect(&Token::Typedef);
        let ty = self.parse_data_type();
        let name = self.expect_ident();
        let end = self.expect(&Token::Semi);
        ModuleItem::Typedef(Typedef { name, ty, span: start.to(end) })
    }

    fn parse_assertion(&mut self, is_statement: bool) -> Assertion {
        let start = self.peek_span();
        let kind = match self.peek() {
            Some(Token::Assert) => AssertKind::Assert,
            Some(Token::Assume) => AssertKind::Assume,
            Some(Token::Cover) => AssertKind::Cover,
            _ => AssertKind::Assert,
        };
        self.pos += 1;
        let is_concurrent = self.eat(&Token::Property);
        self.expect(&Token::LParen);
        let cond = self.parse_expr();
        self.expect(&Token::RParen);
        // Optional pass/fail action blocks for immediate assertions; skip past them.
        if !is_statement && self.eat(&Token::Semi) {
            return Assertion {
                kind,
                is_concurrent,
                cond,
                label: None,
                span: start.to(self.prev_span()),
            };
        }
        if matches!(self.peek(), Some(Token::Semi)) {
            self.pos += 1;
        } else if !self.at_end()
            && !matches!(self.peek(), Some(Token::End) | Some(Token::EndModule))
        {
            // `else <stmt>` action block.
            self.parse_statement();
        }
        Assertion { kind, is_concurrent, cond, label: None, span: start.to(self.prev_span()) }
    }

    // ---- Statements ----

    fn parse_statement(&mut self) -> Statement {
        let start = self.peek_span();
        match self.peek() {
            Some(Token::Begin) => self.parse_block(),
            Some(Token::If) => self.parse_if_stmt(),
            Some(Token::Case) | Some(Token::CaseX) | Some(Token::CaseZ) => self.parse_case_stmt(),
            Some(Token::For) => self.parse_for_stmt(),
            Some(Token::While) => self.parse_while_stmt(),
            Some(Token::Repeat) => self.parse_repeat_stmt(),
            Some(Token::Forever) => self.parse_forever_stmt(),
            Some(Token::Reg) | Some(Token::Logic) | Some(Token::Integer) | Some(Token::Int)
            | Some(Token::Bit) => {
                let decl = self.parse_net_decl();
                Statement::VarDecl { span: decl.span, decl }
            }
            Some(Token::Disable) => {
                self.pos += 1;
                let target = self.expect_ident();
                let end = self.expect(&Token::Semi);
                Statement::Disable { target, span: start.to(end) }
            }
            Some(Token::Return) => {
                self.pos += 1;
                let value = if matches!(self.peek(), Some(Token::Semi)) {
                    None
                } else {
                    Some(self.parse_expr())
                };
                let end = self.expect(&Token::Semi);
                Statement::Return { value, span: start.to(end) }
            }
            Some(Token::At) | Some(Token::Hash) => self.parse_timing_stmt(),
            Some(Token::Assert) | Some(Token::Assume) | Some(Token::Cover) => {
                Statement::Assertion(self.parse_assertion(true))
            }
            Some(Token::Semi) => {
                self.pos += 1;
                Statement::Empty(start)
            }
            Some(Token::SysIdent(_)) => self.parse_sys_call_stmt(),
            _ => self.parse_assign_or_call_stmt(),
        }
    }

    fn parse_stmt_no_semi(&mut self) -> Statement {
        // Used for `for(...; ...; step)`: `step` has no trailing `;` in source.
        let start = self.peek_span();
        let lhs = self.parse_postfix_expr();
        let op = if self.eat(&Token::Le) {
            AssignOp::NonBlocking
        } else {
            self.expect(&Token::Eq);
            AssignOp::Blocking
        };
        let rhs = self.parse_expr();
        Statement::Assign { op, lhs, rhs, span: start.to(self.prev_span()) }
    }

    fn parse_block(&mut self) -> Statement {
        let start = self.peek_span();
        self.expect(&Token::Begin);
        if self.eat(&Token::Colon) {
            self.expect_ident();
        }
        let mut stmts = Vec::new();
        while !matches!(self.peek(), Some(Token::End) | None) {
            let before = self.pos;
            stmts.push(self.parse_statement());
            if self.pos == before {
                self.pos += 1;
            }
        }
        let end = self.expect(&Token::End);
        Statement::Block(stmts, start.to(end))
    }

    fn parse_if_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        self.expect(&Token::If);
        self.expect(&Token::LParen);
        let cond = self.parse_expr();
        self.expect(&Token::RParen);
        let then_branch = Box::new(self.parse_statement());
        let else_branch =
            if self.eat(&Token::Else) { Some(Box::new(self.parse_statement())) } else { None };
        let end = else_branch.as_ref().map(|s| s.span()).unwrap_or_else(|| then_branch.span());
        Statement::If { cond, then_branch, else_branch, span: start.to(end) }
    }

    fn parse_case_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        let kind = match self.peek() {
            Some(Token::Case) => CaseKind::Case,
            Some(Token::CaseX) => CaseKind::CaseX,
            Some(Token::CaseZ) => CaseKind::CaseZ,
            _ => CaseKind::Case,
        };
        self.pos += 1;
        self.expect(&Token::LParen);
        let scrutinee = self.parse_expr();
        self.expect(&Token::RParen);
        let mut arms = Vec::new();
        while !matches!(self.peek(), Some(Token::EndCase) | None) {
            let arm_start = self.peek_span();
            let (labels, is_default) = if self.eat(&Token::Default) {
                (Vec::new(), true)
            } else {
                let mut labels = vec![self.parse_expr()];
                while self.eat(&Token::Comma) {
                    labels.push(self.parse_expr());
                }
                (labels, false)
            };
            self.expect(&Token::Colon);
            let body = self.parse_statement();
            let span = arm_start.to(body.span());
            arms.push(CaseArm { labels, is_default, body, span });
        }
        let end = self.expect(&Token::EndCase);
        Statement::Case { kind, scrutinee, arms, span: start.to(end) }
    }

    fn parse_for_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        self.expect(&Token::For);
        self.expect(&Token::LParen);
        let init = Box::new(
            if matches!(
                self.peek(),
                Some(Token::Reg) | Some(Token::Integer) | Some(Token::Int) | Some(Token::Logic)
            ) {
                let decl = self.parse_net_decl();
                Statement::VarDecl { span: decl.span, decl }
            } else {
                let s = self.parse_stmt_no_semi();
                self.expect(&Token::Semi);
                s
            },
        );
        let cond = self.parse_expr();
        self.expect(&Token::Semi);
        let step = Box::new(self.parse_stmt_no_semi());
        self.expect(&Token::RParen);
        let body = Box::new(self.parse_statement());
        let end = body.span();
        Statement::For { init, cond, step, body, span: start.to(end) }
    }

    fn parse_while_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        self.expect(&Token::While);
        self.expect(&Token::LParen);
        let cond = self.parse_expr();
        self.expect(&Token::RParen);
        let body = Box::new(self.parse_statement());
        let end = body.span();
        Statement::While { cond, body, span: start.to(end) }
    }

    fn parse_repeat_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        self.expect(&Token::Repeat);
        self.expect(&Token::LParen);
        let count = self.parse_expr();
        self.expect(&Token::RParen);
        let body = Box::new(self.parse_statement());
        let end = body.span();
        Statement::Repeat { count, body, span: start.to(end) }
    }

    fn parse_forever_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        self.expect(&Token::Forever);
        let body = Box::new(self.parse_statement());
        let end = body.span();
        Statement::Forever { body, span: start.to(end) }
    }

    fn parse_timing_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        let (delay, sensitivity) = if matches!(self.peek(), Some(Token::Hash)) {
            self.pos += 1;
            let d = self.parse_primary_expr();
            (Some(d), None)
        } else {
            (None, Some(self.parse_sensitivity()))
        };
        let body = Box::new(self.parse_statement());
        let end = body.span();
        Statement::Timing { delay, sensitivity, body, span: start.to(end) }
    }

    fn parse_sys_call_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        let name = match self.peek().cloned() {
            Some(Token::SysIdent(n)) => {
                self.pos += 1;
                n
            }
            _ => String::from("<error>"),
        };
        let mut args = Vec::new();
        if self.eat(&Token::LParen) {
            while !matches!(self.peek(), Some(Token::RParen) | None) {
                args.push(self.parse_expr());
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
            self.expect(&Token::RParen);
        }
        let end = self.expect(&Token::Semi);
        Statement::Call { name, args, span: start.to(end) }
    }

    fn parse_assign_or_call_stmt(&mut self) -> Statement {
        let start = self.peek_span();
        // Parsed as a postfix (lvalue-shaped) expression, not a full binary
        // expression: otherwise `o <= o + 1` would greedily parse `<=` as the
        // comparison operator instead of the non-blocking assignment operator.
        let lhs = self.parse_postfix_expr();
        match self.peek() {
            Some(Token::Eq) => {
                self.pos += 1;
                let rhs = self.parse_expr();
                let end = self.expect(&Token::Semi);
                Statement::Assign { op: AssignOp::Blocking, lhs, rhs, span: start.to(end) }
            }
            Some(Token::Le) => {
                self.pos += 1;
                let rhs = self.parse_expr();
                let end = self.expect(&Token::Semi);
                Statement::Assign { op: AssignOp::NonBlocking, lhs, rhs, span: start.to(end) }
            }
            _ => {
                // Bare task call or ident used as expression-statement.
                let end = if self.eat(&Token::Semi) {
                    self.prev_span()
                } else {
                    self.error(format!("expected `;`, found {}", self.describe_current()));
                    self.recover_to_stmt_boundary();
                    self.prev_span()
                };
                let name = match &lhs.kind {
                    ExprKind::Ident(n) => n.clone(),
                    ExprKind::Call { name, .. } => name.clone(),
                    _ => String::new(),
                };
                let args = match lhs.kind {
                    ExprKind::Call { args, .. } => args,
                    _ => Vec::new(),
                };
                Statement::Call { name, args, span: start.to(end) }
            }
        }
    }

    // ---- Expressions (Pratt parser) ----

    pub fn parse_expr(&mut self) -> Expr {
        self.parse_ternary_expr()
    }

    fn parse_ternary_expr(&mut self) -> Expr {
        let cond = self.parse_binary_expr(0);
        if self.eat(&Token::Question) {
            let then_branch = self.parse_ternary_expr();
            self.expect(&Token::Colon);
            let else_branch = self.parse_ternary_expr();
            let span = cond.span.to(else_branch.span);
            return Expr {
                kind: ExprKind::Ternary {
                    cond: Box::new(cond),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                },
                span,
            };
        }
        cond
    }

    fn parse_binary_expr(&mut self, min_bp: u8) -> Expr {
        let mut lhs = self.parse_unary_expr();
        #[allow(clippy::while_let_loop)]
        loop {
            let Some((op, l_bp, r_bp)) = self.peek_binop() else {
                break;
            };
            if l_bp < min_bp {
                break;
            }
            self.pos += 1;
            let rhs = self.parse_binary_expr(r_bp);
            let span = lhs.span.to(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary { op, lhs: Box::new(lhs), rhs: Box::new(rhs) },
                span,
            };
        }
        lhs
    }

    fn peek_binop(&self) -> Option<(BinOp, u8, u8)> {
        let op = match self.peek()? {
            Token::OrOr => (BinOp::LogOr, 1, 2),
            Token::AndAnd => (BinOp::LogAnd, 3, 4),
            Token::Pipe => (BinOp::BitOr, 5, 6),
            Token::Caret => (BinOp::BitXor, 7, 8),
            Token::TildeCaret | Token::CaretTilde => (BinOp::BitXnor, 7, 8),
            Token::Amp => (BinOp::BitAnd, 9, 10),
            Token::EqEq => (BinOp::Eq, 11, 12),
            Token::Ne => (BinOp::Ne, 11, 12),
            Token::CaseEq => (BinOp::CaseEq, 11, 12),
            Token::CaseNe => (BinOp::CaseNe, 11, 12),
            Token::Lt => (BinOp::Lt, 13, 14),
            Token::Gt => (BinOp::Gt, 13, 14),
            Token::Le => (BinOp::Le, 13, 14),
            Token::Ge => (BinOp::Ge, 13, 14),
            Token::Shl => (BinOp::Shl, 15, 16),
            Token::Shr => (BinOp::Shr, 15, 16),
            Token::ShlArith => (BinOp::ShlArith, 15, 16),
            Token::ShrArith => (BinOp::ShrArith, 15, 16),
            Token::Plus => (BinOp::Add, 17, 18),
            Token::Minus => (BinOp::Sub, 17, 18),
            Token::Star => (BinOp::Mul, 19, 20),
            Token::Slash => (BinOp::Div, 19, 20),
            Token::Percent => (BinOp::Mod, 19, 20),
            Token::StarStar => (BinOp::Pow, 21, 22),
            _ => return None,
        };
        Some(op)
    }

    fn parse_unary_expr(&mut self) -> Expr {
        let start = self.peek_span();
        let op = match self.peek() {
            Some(Token::Bang) => Some(UnOp::Not),
            Some(Token::Tilde) => Some(UnOp::BitNot),
            Some(Token::Minus) => Some(UnOp::Neg),
            Some(Token::Plus) => Some(UnOp::Plus),
            Some(Token::Amp) => Some(UnOp::AndReduce),
            Some(Token::TildeAmp) => Some(UnOp::NandReduce),
            Some(Token::Pipe) => Some(UnOp::OrReduce),
            Some(Token::TildePipe) => Some(UnOp::NorReduce),
            Some(Token::Caret) => Some(UnOp::XorReduce),
            Some(Token::TildeCaret) | Some(Token::CaretTilde) => Some(UnOp::XnorReduce),
            _ => None,
        };
        if let Some(op) = op {
            self.pos += 1;
            let expr = self.parse_unary_expr();
            let span = start.to(expr.span);
            return Expr { kind: ExprKind::Unary { op, expr: Box::new(expr) }, span };
        }
        self.parse_postfix_expr()
    }

    fn parse_postfix_expr(&mut self) -> Expr {
        let mut expr = self.parse_primary_expr();
        loop {
            match self.peek() {
                Some(Token::Dot) => {
                    self.pos += 1;
                    let name = self.expect_ident();
                    let span = expr.span.to(self.prev_span());
                    expr =
                        Expr { kind: ExprKind::Field { base: Box::new(expr), field: name }, span };
                }
                Some(Token::LBracket) => {
                    self.pos += 1;
                    let first = self.parse_expr();
                    let result = if self.eat(&Token::Colon) {
                        let lsb = self.parse_expr();
                        let end = self.expect(&Token::RBracket);
                        Expr {
                            kind: ExprKind::PartSelect {
                                base: Box::new(expr.clone()),
                                msb: Box::new(first),
                                lsb: Box::new(lsb),
                            },
                            span: expr.span.to(end),
                        }
                    } else if let Some(plus) = match self.peek() {
                        Some(Token::PlusColon) => Some(true),
                        Some(Token::MinusColon) => Some(false),
                        _ => None,
                    } {
                        self.pos += 1;
                        let width = self.parse_expr();
                        let end = self.expect(&Token::RBracket);
                        Expr {
                            kind: ExprKind::IndexedPartSelect {
                                base: Box::new(expr.clone()),
                                start: Box::new(first),
                                width: Box::new(width),
                                plus,
                            },
                            span: expr.span.to(end),
                        }
                    } else {
                        let end = self.expect(&Token::RBracket);
                        Expr {
                            kind: ExprKind::Index {
                                base: Box::new(expr.clone()),
                                index: Box::new(first),
                            },
                            span: expr.span.to(end),
                        }
                    };
                    expr = result;
                }
                _ => break,
            }
        }
        expr
    }

    fn parse_primary_expr(&mut self) -> Expr {
        let start = self.peek_span();
        match self.peek().cloned() {
            Some(Token::Number(raw)) => {
                self.pos += 1;
                Expr { kind: ExprKind::Number(parse_number(&raw)), span: start }
            }
            Some(Token::StringLit(s)) => {
                self.pos += 1;
                Expr {
                    kind: ExprKind::Number(NumberLit {
                        raw: s,
                        width: None,
                        signed: false,
                        value: None,
                    }),
                    span: start,
                }
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let expr = self.parse_expr();
                self.expect(&Token::RParen);
                expr
            }
            Some(Token::LBrace) => self.parse_concat_expr(),
            Some(Token::SysIdent(name)) => {
                self.pos += 1;
                let args = if self.eat(&Token::LParen) {
                    let a = self.parse_call_args();
                    self.expect(&Token::RParen);
                    a
                } else {
                    Vec::new()
                };
                let span = start.to(self.prev_span());
                Expr { kind: ExprKind::SysCall { name, args }, span }
            }
            Some(Token::Ident(name)) | Some(Token::EscapedIdent(name)) => {
                self.pos += 1;
                self.parse_ident_expr(name, start)
            }
            other => {
                self.error(format!(
                    "expected expression, found {}",
                    other.map(|t| t.to_string()).unwrap_or_else(|| "end of input".to_string())
                ));
                Expr { kind: ExprKind::Ident("<error>".into()), span: start }
            }
        }
    }

    fn parse_ident_expr(&mut self, name: String, start: Span) -> Expr {
        if self.eat(&Token::LParen) {
            let args = self.parse_call_args();
            let end = self.expect(&Token::RParen);
            return Expr { kind: ExprKind::Call { name, args }, span: start.to(end) };
        }
        Expr { kind: ExprKind::Ident(name), span: start }
    }

    fn parse_call_args(&mut self) -> Vec<Expr> {
        let mut args = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            args.push(self.parse_expr());
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        args
    }

    fn parse_concat_expr(&mut self) -> Expr {
        let start = self.peek_span();
        self.expect(&Token::LBrace);
        let first = self.parse_expr();
        if self.eat(&Token::LBrace) {
            // Replication: `{count{expr, expr, ...}}`
            let mut items = vec![self.parse_expr()];
            while self.eat(&Token::Comma) {
                items.push(self.parse_expr());
            }
            self.expect(&Token::RBrace);
            let end = self.expect(&Token::RBrace);
            let value = if items.len() == 1 {
                items.pop().unwrap()
            } else {
                Expr { kind: ExprKind::Concat(items), span: start.to(end) }
            };
            return Expr {
                kind: ExprKind::Replicate { count: Box::new(first), value: Box::new(value) },
                span: start.to(end),
            };
        }
        let mut items = vec![first];
        while self.eat(&Token::Comma) {
            items.push(self.parse_expr());
        }
        let end = self.expect(&Token::RBrace);
        Expr { kind: ExprKind::Concat(items), span: start.to(end) }
    }
}

/// Parses a Verilog number literal (`8'hFF`, `4'b10x1`, `10`, `'d5`) into its
/// width/sign/value components. `x`/`z`/`?` bits leave `value` as `None`.
pub fn parse_number(raw: &str) -> NumberLit {
    if let Some(tick) = raw.find('\'') {
        let width_str = &raw[..tick];
        let width = width_str.parse::<u32>().ok();
        let rest = &raw[tick + 1..];
        let (signed, rest) =
            if let Some(r) = rest.strip_prefix('s').or_else(|| rest.strip_prefix('S')) {
                (true, r)
            } else {
                (false, rest)
            };
        let mut chars = rest.chars();
        let radix_char = chars.next().unwrap_or('d');
        let digits: String = chars.filter(|c| *c != '_').collect();
        let radix = match radix_char.to_ascii_lowercase() {
            'b' => 2,
            'o' => 8,
            'h' => 16,
            _ => 10,
        };
        let value = if digits.chars().any(|c| matches!(c, 'x' | 'X' | 'z' | 'Z' | '?')) {
            None
        } else {
            i128::from_str_radix(&digits, radix).ok()
        };
        NumberLit { raw: raw.to_string(), width, signed, value }
    } else {
        let digits: String = raw.chars().filter(|c| *c != '_').collect();
        let value = digits.parse::<i128>().ok();
        NumberLit { raw: raw.to_string(), width: None, signed: false, value }
    }
}
