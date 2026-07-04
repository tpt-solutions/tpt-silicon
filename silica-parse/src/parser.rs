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

/// Parses `source` into an [`Ast`], collecting as many diagnostics as possible
/// rather than stopping at the first error (error recovery via panic-mode
/// synchronization at item/statement boundaries).
pub fn parse(source: &str) -> (Ast, Vec<Diagnostic>) {
    let (tokens, lex_errors) = lex(source);
    let eof_span = Span::new(source.len() as u32, source.len() as u32);
    let mut parser = Parser {
        tokens,
        pos: 0,
        diagnostics: lex_errors
            .into_iter()
            .map(|s| Diagnostic::new("invalid token", s))
            .collect(),
        eof_span,
    };
    let ast = parser.parse_ast();
    (ast, parser.diagnostics)
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos).map(|(t, _)| t)
    }

    fn peek_at(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset).map(|(t, _)| t)
    }

    fn peek_span(&self) -> Span {
        self.tokens
            .get(self.pos)
            .map(|(_, s)| *s)
            .unwrap_or(self.eof_span)
    }

    fn at_end(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn error(&mut self, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::new(message, self.peek_span()));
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
            self.error(format!(
                "expected {tok}, found {}",
                self.peek()
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "end of input".to_string())
            ));
        }
        span
    }

    fn expect_ident(&mut self) -> String {
        match self.peek().cloned() {
            Some(Token::Ident(name)) => {
                self.pos += 1;
                name
            }
            other => {
                self.error(format!(
                    "expected identifier, found {}",
                    other
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| "end of input".to_string())
                ));
                String::from("<error>")
            }
        }
    }

    /// Skips tokens until we reach a likely item boundary, so parsing can
    /// continue after an error instead of aborting the whole file.
    fn recover_to_item_boundary(&mut self) {
        while let Some(tok) = self.peek() {
            match tok {
                Token::Module | Token::Enum | Token::Struct | Token::Trait | Token::Impl => break,
                _ => {
                    self.pos += 1;
                }
            }
        }
    }

    /// Skips tokens until a statement boundary (`;` consumed, or `}` left for the caller).
    fn recover_to_stmt_boundary(&mut self) {
        while let Some(tok) = self.peek() {
            match tok {
                Token::Semi => {
                    self.pos += 1;
                    return;
                }
                Token::RBrace => return,
                _ => {
                    self.pos += 1;
                }
            }
        }
    }

    fn parse_ast(&mut self) -> Ast {
        let mut items = Vec::new();
        while !self.at_end() {
            let before = self.pos;
            match self.peek() {
                Some(Token::Module) => items.push(Item::Module(self.parse_module())),
                Some(Token::Enum) => items.push(Item::Enum(self.parse_enum())),
                Some(Token::Struct) => items.push(Item::Struct(self.parse_struct())),
                Some(Token::Trait) => items.push(Item::Trait(self.parse_trait())),
                Some(Token::Impl) => items.push(Item::Impl(self.parse_impl())),
                Some(other) => {
                    self.error(format!("expected item, found {other}"));
                    self.recover_to_item_boundary();
                }
                None => break,
            }
            if self.pos == before {
                // Safety valve: guarantee forward progress even on unexpected states.
                self.pos += 1;
            }
        }
        Ast { items }
    }

    // ---- Items ----

    fn parse_module(&mut self) -> ModuleDef {
        let start = self.peek_span();
        self.expect(&Token::Module);
        let name = self.expect_ident();
        let generics = self.parse_optional_generics();
        let ports = if self.eat(&Token::LParen) {
            let ports = self.parse_ports();
            self.expect(&Token::RParen);
            ports
        } else {
            Vec::new()
        };
        let where_clause = if self.eat(&Token::Where) {
            self.parse_where_clause()
        } else {
            Vec::new()
        };
        self.expect(&Token::LBrace);
        let body = self.parse_stmt_list_until_rbrace();
        let end = self.expect(&Token::RBrace);
        ModuleDef {
            name,
            generics,
            ports,
            where_clause,
            body,
            span: start.to(end),
        }
    }

    fn parse_optional_generics(&mut self) -> Vec<GenericParam> {
        if !self.eat(&Token::Lt) {
            return Vec::new();
        }
        let mut params = Vec::new();
        while !matches!(self.peek(), Some(Token::Gt) | None) {
            let span_start = self.peek_span();
            let name = self.expect_ident();
            let bound = if self.eat(&Token::Colon) {
                self.parse_generic_bound()
            } else {
                GenericBound::None
            };
            params.push(GenericParam {
                name,
                bound,
                span: span_start,
            });
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        self.expect(&Token::Gt);
        params
    }

    fn parse_generic_bound(&mut self) -> GenericBound {
        let ty = self.parse_type();
        if self.eat(&Token::DotDot) {
            let hi = self.parse_type();
            return GenericBound::WidthRange(ty, hi);
        }
        match &ty {
            TypeExpr::UInt(_) | TypeExpr::IInt(_) | TypeExpr::Bit => GenericBound::Const(ty),
            TypeExpr::Named(name, args) if args.is_empty() => GenericBound::Trait(name.clone()),
            _ => GenericBound::Const(ty),
        }
    }

    fn parse_ports(&mut self) -> Vec<Port> {
        let mut ports = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            let span_start = self.peek_span();
            let name = self.expect_ident();
            self.expect(&Token::Colon);
            let ty = self.parse_type();
            ports.push(Port {
                name,
                ty,
                span: span_start,
            });
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        ports
    }

    fn parse_where_clause(&mut self) -> Vec<Expr> {
        let mut exprs = Vec::new();
        loop {
            if matches!(self.peek(), Some(Token::LBrace) | None) {
                break;
            }
            exprs.push(self.parse_expr());
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        exprs
    }

    fn parse_enum(&mut self) -> EnumDef {
        let start = self.peek_span();
        self.expect(&Token::Enum);
        let name = self.expect_ident();
        let generics = self.parse_optional_generics();
        self.expect(&Token::LBrace);
        let mut variants = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let vstart = self.peek_span();
            let vname = self.expect_ident();
            let kind = if self.eat(&Token::LParen) {
                let mut types = Vec::new();
                while !matches!(self.peek(), Some(Token::RParen) | None) {
                    types.push(self.parse_type());
                    if !self.eat(&Token::Comma) {
                        break;
                    }
                }
                self.expect(&Token::RParen);
                VariantKind::Tuple(types)
            } else if self.eat(&Token::LBrace) {
                let mut fields = Vec::new();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let fname = self.expect_ident();
                    self.expect(&Token::Colon);
                    let fty = self.parse_type();
                    fields.push((fname, fty));
                    if !self.eat(&Token::Comma) {
                        break;
                    }
                }
                self.expect(&Token::RBrace);
                VariantKind::Struct(fields)
            } else {
                VariantKind::Unit
            };
            variants.push(EnumVariant {
                name: vname,
                kind,
                span: vstart,
            });
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        let end = self.expect(&Token::RBrace);
        EnumDef {
            name,
            generics,
            variants,
            span: start.to(end),
        }
    }

    fn parse_struct(&mut self) -> StructDef {
        let start = self.peek_span();
        self.expect(&Token::Struct);
        let name = self.expect_ident();
        let generics = self.parse_optional_generics();
        self.expect(&Token::LBrace);
        let mut fields = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let fname = self.expect_ident();
            self.expect(&Token::Colon);
            let fty = self.parse_type();
            fields.push((fname, fty));
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        let end = self.expect(&Token::RBrace);
        StructDef {
            name,
            generics,
            fields,
            span: start.to(end),
        }
    }

    fn parse_trait(&mut self) -> TraitDef {
        let start = self.peek_span();
        self.expect(&Token::Trait);
        let name = self.expect_ident();
        self.expect(&Token::LBrace);
        let mut depth = 1usize;
        while depth > 0 && !self.at_end() {
            match self.peek() {
                Some(Token::LBrace) => depth += 1,
                Some(Token::RBrace) => depth -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        TraitDef { name, span: start }
    }

    fn parse_impl(&mut self) -> ImplBlock {
        let start = self.peek_span();
        self.expect(&Token::Impl);
        let first = self.expect_ident();
        let (trait_name, type_name) = if self.eat(&Token::For) {
            let ty = self.expect_ident();
            (Some(first), ty)
        } else {
            (None, first)
        };
        self.expect(&Token::LBrace);
        let mut depth = 1usize;
        while depth > 0 && !self.at_end() {
            match self.peek() {
                Some(Token::LBrace) => depth += 1,
                Some(Token::RBrace) => depth -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        ImplBlock {
            trait_name,
            type_name,
            span: start,
        }
    }

    // ---- Types ----

    fn parse_type(&mut self) -> TypeExpr {
        match self.peek().cloned() {
            Some(Token::LBracket) => {
                self.pos += 1;
                let elem = self.parse_type();
                self.expect(&Token::Semi);
                let size = self.parse_expr();
                self.expect(&Token::RBracket);
                TypeExpr::Array(Box::new(elem), Box::new(size))
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let mut types = Vec::new();
                while !matches!(self.peek(), Some(Token::RParen) | None) {
                    types.push(self.parse_type());
                    if !self.eat(&Token::Comma) {
                        break;
                    }
                }
                self.expect(&Token::RParen);
                TypeExpr::Tuple(types)
            }
            Some(Token::Ident(name)) => {
                self.pos += 1;
                self.parse_named_type(name)
            }
            other => {
                self.error(format!(
                    "expected type, found {}",
                    other
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| "end of input".to_string())
                ));
                TypeExpr::Named("<error>".into(), Vec::new())
            }
        }
    }

    fn parse_named_type(&mut self, name: String) -> TypeExpr {
        if let Some(width) = parse_uint_width(&name) {
            return TypeExpr::UInt(width);
        }
        if let Some(width) = parse_iint_width(&name) {
            return TypeExpr::IInt(width);
        }
        if name == "Bit" {
            return TypeExpr::Bit;
        }
        if name == "Clock" {
            return TypeExpr::Clock;
        }
        if name == "Reset" {
            return TypeExpr::Reset;
        }
        if !self.eat(&Token::Lt) {
            return TypeExpr::Named(name, Vec::new());
        }
        if name == "Fixed" {
            let total = self.parse_const_int();
            self.expect(&Token::Comma);
            let frac = self.parse_const_int();
            self.expect(&Token::Gt);
            return TypeExpr::Fixed(total as u32, frac as u32);
        }
        let mut args = Vec::new();
        while !matches!(self.peek(), Some(Token::Gt) | None) {
            args.push(self.parse_type_arg());
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        self.expect(&Token::Gt);
        match name.as_str() {
            "In" => TypeExpr::In(Box::new(arg0_type(args))),
            "Out" => TypeExpr::Out(Box::new(arg0_type(args))),
            "InOut" => TypeExpr::InOut(Box::new(arg0_type(args))),
            "Reg" => TypeExpr::Reg(Box::new(arg0_type(args))),
            "Wire" => TypeExpr::Wire(Box::new(arg0_type(args))),
            _ => TypeExpr::Named(name, args),
        }
    }

    fn parse_type_arg(&mut self) -> TypeArg {
        // Disambiguate `depth` (a const expr, usually an int literal or ident)
        // from a type by trying a type parse only when it looks type-shaped.
        match self.peek().cloned() {
            Some(Token::Int(_)) => TypeArg::Const(self.parse_expr()),
            _ => TypeArg::Type(self.parse_type()),
        }
    }

    fn parse_const_int(&mut self) -> i128 {
        match self.peek().cloned() {
            Some(Token::Int(v)) => {
                self.pos += 1;
                v
            }
            _ => {
                self.error("expected integer literal");
                0
            }
        }
    }

    // ---- Statements ----

    fn parse_stmt_list_until_rbrace(&mut self) -> Vec<Stmt> {
        let mut stmts = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let before = self.pos;
            stmts.push(self.parse_stmt());
            if self.pos == before {
                self.pos += 1;
            }
        }
        stmts
    }

    fn parse_stmt(&mut self) -> Stmt {
        match self.peek() {
            Some(Token::Let) => self.parse_let_stmt(),
            Some(Token::On) => self.parse_on_stmt(),
            Some(Token::When) => self.parse_when_stmt(),
            Some(Token::Match) => self.parse_match_stmt(),
            _ => self.parse_expr_stmt(),
        }
    }

    fn parse_let_stmt(&mut self) -> Stmt {
        let start = self.peek_span();
        self.expect(&Token::Let);
        let name = self.expect_ident();
        let ty = if self.eat(&Token::Colon) {
            Some(self.parse_type())
        } else {
            None
        };
        self.expect(&Token::Eq);
        let value = self.parse_expr();
        let end = self.expect(&Token::Semi);
        Stmt::Let {
            name,
            ty,
            value,
            span: start.to(end),
        }
    }

    fn parse_on_stmt(&mut self) -> Stmt {
        let start = self.peek_span();
        self.expect(&Token::On);
        let clock = self.parse_postfix_expr();
        // The clock expression is expected to end in `.rising` / `.falling`;
        // extract the edge and re-express the clock as just the identifier.
        let (clock, edge) = split_edge(clock, self);
        self.expect(&Token::LBrace);
        let body = self.parse_stmt_list_until_rbrace();
        let end = self.expect(&Token::RBrace);
        Stmt::On {
            clock,
            edge,
            body,
            span: start.to(end),
        }
    }

    fn parse_when_stmt(&mut self) -> Stmt {
        let start = self.peek_span();
        let mut arms = Vec::new();
        self.expect(&Token::When);
        let cond = self.parse_expr();
        self.expect(&Token::LBrace);
        let body = self.parse_stmt_list_until_rbrace();
        self.expect(&Token::RBrace);
        arms.push((cond, body));
        let mut otherwise = None;
        while self.eat(&Token::Otherwise) {
            if self.eat(&Token::When) {
                let cond = self.parse_expr();
                self.expect(&Token::LBrace);
                let body = self.parse_stmt_list_until_rbrace();
                self.expect(&Token::RBrace);
                arms.push((cond, body));
            } else {
                self.expect(&Token::LBrace);
                let body = self.parse_stmt_list_until_rbrace();
                self.expect(&Token::RBrace);
                otherwise = Some(body);
                break;
            }
        }
        Stmt::When {
            arms,
            otherwise,
            span: start,
        }
    }

    fn parse_match_stmt(&mut self) -> Stmt {
        let start = self.peek_span();
        self.expect(&Token::Match);
        let scrutinee = self.parse_expr();
        self.expect(&Token::LBrace);
        let mut arms = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let arm_start = self.peek_span();
            let pattern = self.parse_pattern();
            self.expect(&Token::FatArrow);
            let body = if self.eat(&Token::LBrace) {
                let stmts = self.parse_stmt_list_until_rbrace();
                self.expect(&Token::RBrace);
                stmts
            } else {
                let expr = self.parse_expr();
                let span = expr.span;
                vec![Stmt::Expr { expr, span }]
            };
            arms.push(MatchArm {
                pattern,
                body,
                span: arm_start,
            });
            self.eat(&Token::Comma);
        }
        let end = self.expect(&Token::RBrace);
        Stmt::Match {
            scrutinee,
            arms,
            span: start.to(end),
        }
    }

    fn parse_expr_stmt(&mut self) -> Stmt {
        let expr = self.parse_expr();
        let span = expr.span;
        if !matches!(self.peek(), Some(Token::RBrace)) && !self.eat(&Token::Semi) {
            self.error(format!(
                "expected `;`, found {}",
                self.peek()
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "end of input".to_string())
            ));
            self.recover_to_stmt_boundary();
        }
        Stmt::Expr { expr, span }
    }

    fn parse_pattern(&mut self) -> Pattern {
        match self.peek().cloned() {
            Some(Token::Ident(name)) if name == "_" => {
                self.pos += 1;
                Pattern::Wildcard
            }
            Some(Token::Ident(name)) => {
                self.pos += 1;
                let mut path = name;
                while self.eat(&Token::ColonColon) {
                    path.push_str("::");
                    path.push_str(&self.expect_ident());
                }
                if self.eat(&Token::LParen) {
                    let mut pats = Vec::new();
                    while !matches!(self.peek(), Some(Token::RParen) | None) {
                        pats.push(self.parse_pattern());
                        if !self.eat(&Token::Comma) {
                            break;
                        }
                    }
                    self.expect(&Token::RParen);
                    Pattern::Variant {
                        path,
                        fields: VariantPatternFields::Tuple(pats),
                    }
                } else if self.eat(&Token::LBrace) {
                    let mut fields = Vec::new();
                    while !matches!(self.peek(), Some(Token::RBrace) | None) {
                        let fname = self.expect_ident();
                        let pat = if self.eat(&Token::Colon) {
                            self.parse_pattern()
                        } else {
                            Pattern::Ident(fname.clone())
                        };
                        fields.push((fname, pat));
                        if !self.eat(&Token::Comma) {
                            break;
                        }
                    }
                    self.expect(&Token::RBrace);
                    Pattern::Variant {
                        path,
                        fields: VariantPatternFields::Struct(fields),
                    }
                } else if path.contains("::") {
                    Pattern::Variant {
                        path,
                        fields: VariantPatternFields::Unit,
                    }
                } else {
                    // A bare lowercase-ish identifier with no path/args is a binding;
                    // an uppercase one with no args is a unit variant.
                    if path.chars().next().is_some_and(|c| c.is_uppercase()) {
                        Pattern::Variant {
                            path,
                            fields: VariantPatternFields::Unit,
                        }
                    } else {
                        Pattern::Ident(path)
                    }
                }
            }
            Some(Token::Int(v)) => {
                self.pos += 1;
                Pattern::IntLit(v)
            }
            Some(Token::True) => {
                self.pos += 1;
                Pattern::BoolLit(true)
            }
            Some(Token::False) => {
                self.pos += 1;
                Pattern::BoolLit(false)
            }
            other => {
                self.error(format!(
                    "expected pattern, found {}",
                    other
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| "end of input".to_string())
                ));
                Pattern::Wildcard
            }
        }
    }

    // ---- Expressions (Pratt parser) ----

    pub fn parse_expr(&mut self) -> Expr {
        self.parse_binary_expr(0)
    }

    fn parse_binary_expr(&mut self, min_bp: u8) -> Expr {
        let mut lhs = self.parse_unary_expr();
        // Not a plain `while let`: the loop also breaks on binding power,
        // so it needs the full `loop` + two break conditions.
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
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        lhs
    }

    fn peek_binop(&self) -> Option<(BinOp, u8, u8)> {
        let op = match self.peek()? {
            Token::OrOr => (BinOp::Or, 1, 2),
            Token::AndAnd => (BinOp::And, 3, 4),
            Token::EqEq => (BinOp::Eq, 5, 6),
            Token::Ne => (BinOp::Ne, 5, 6),
            Token::Lt => (BinOp::Lt, 5, 6),
            Token::Gt => (BinOp::Gt, 5, 6),
            Token::Le => (BinOp::Le, 5, 6),
            Token::Ge => (BinOp::Ge, 5, 6),
            Token::Pipe => (BinOp::BitOr, 7, 8),
            Token::Caret => (BinOp::BitXor, 9, 10),
            Token::Amp => (BinOp::BitAnd, 11, 12),
            Token::Plus => (BinOp::Add, 13, 14),
            Token::Minus => (BinOp::Sub, 13, 14),
            Token::Star => (BinOp::Mul, 15, 16),
            Token::Slash => (BinOp::Div, 15, 16),
            Token::Percent => (BinOp::Rem, 15, 16),
            _ => return None,
        };
        Some(op)
    }

    fn parse_unary_expr(&mut self) -> Expr {
        let start = self.peek_span();
        match self.peek() {
            Some(Token::Bang) => {
                self.pos += 1;
                let expr = self.parse_unary_expr();
                let span = start.to(expr.span);
                Expr {
                    kind: ExprKind::Unary {
                        op: UnOp::Not,
                        expr: Box::new(expr),
                    },
                    span,
                }
            }
            Some(Token::Minus) => {
                self.pos += 1;
                let expr = self.parse_unary_expr();
                let span = start.to(expr.span);
                Expr {
                    kind: ExprKind::Unary {
                        op: UnOp::Neg,
                        expr: Box::new(expr),
                    },
                    span,
                }
            }
            _ => self.parse_cast_expr(),
        }
    }

    fn parse_cast_expr(&mut self) -> Expr {
        let mut expr = self.parse_postfix_expr();
        while self.eat(&Token::As) {
            let ty = self.parse_type();
            let span = expr.span;
            expr = Expr {
                kind: ExprKind::Cast {
                    expr: Box::new(expr),
                    ty,
                },
                span,
            };
        }
        expr
    }

    fn parse_postfix_expr(&mut self) -> Expr {
        let mut expr = self.parse_primary_expr();
        loop {
            match self.peek() {
                Some(Token::Dot) => {
                    self.pos += 1;
                    let name = self.expect_ident();
                    if self.eat(&Token::LParen) {
                        let args = self.parse_call_args_positional();
                        let end = self.expect(&Token::RParen);
                        let span = expr.span.to(end);
                        expr = Expr {
                            kind: ExprKind::MethodCall {
                                receiver: Box::new(expr),
                                method: name,
                                args,
                            },
                            span,
                        };
                    } else {
                        let span = expr.span.to(self.peek_span());
                        expr = Expr {
                            kind: ExprKind::Field {
                                receiver: Box::new(expr),
                                field: name,
                            },
                            span,
                        };
                    }
                }
                Some(Token::LParen) => {
                    self.pos += 1;
                    let args = self.parse_call_args();
                    let end = self.expect(&Token::RParen);
                    let span = expr.span.to(end);
                    expr = Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                        },
                        span,
                    };
                }
                Some(Token::LBracket) => {
                    self.pos += 1;
                    let index = self.parse_expr();
                    let end = self.expect(&Token::RBracket);
                    let span = expr.span.to(end);
                    expr = Expr {
                        kind: ExprKind::Index {
                            base: Box::new(expr),
                            index: Box::new(index),
                        },
                        span,
                    };
                }
                _ => break,
            }
        }
        expr
    }

    fn parse_call_args(&mut self) -> Vec<CallArg> {
        let mut args = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            // Named argument: `ident: expr`
            if let (Some(Token::Ident(name)), Some(Token::Colon)) =
                (self.peek().cloned(), self.peek_at(1).cloned())
            {
                self.pos += 2;
                let value = self.parse_expr();
                args.push(CallArg::Named(name, value));
            } else {
                args.push(CallArg::Positional(self.parse_expr()));
            }
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        args
    }

    fn parse_call_args_positional(&mut self) -> Vec<Expr> {
        let mut args = Vec::new();
        while !matches!(self.peek(), Some(Token::RParen) | None) {
            args.push(self.parse_expr());
            if !self.eat(&Token::Comma) {
                break;
            }
        }
        args
    }

    fn parse_primary_expr(&mut self) -> Expr {
        let start = self.peek_span();
        match self.peek().cloned() {
            Some(Token::Int(v)) => {
                self.pos += 1;
                Expr {
                    kind: ExprKind::IntLit(v),
                    span: start,
                }
            }
            Some(Token::HexInt(s)) => {
                self.pos += 1;
                let v = i128::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X").replace('_', "").as_str(), 16)
                    .unwrap_or(0);
                Expr {
                    kind: ExprKind::IntLit(v),
                    span: start,
                }
            }
            Some(Token::Float(v)) => {
                self.pos += 1;
                Expr {
                    kind: ExprKind::FloatLit(v),
                    span: start,
                }
            }
            Some(Token::True) => {
                self.pos += 1;
                Expr {
                    kind: ExprKind::BoolLit(true),
                    span: start,
                }
            }
            Some(Token::False) => {
                self.pos += 1;
                Expr {
                    kind: ExprKind::BoolLit(false),
                    span: start,
                }
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let expr = self.parse_expr();
                self.expect(&Token::RParen);
                expr
            }
            Some(Token::LBracket) => self.parse_array_expr(),
            Some(Token::When) => self.parse_when_expr(),
            Some(Token::Ident(name)) => {
                self.pos += 1;
                self.parse_ident_expr(name, start)
            }
            other => {
                self.error(format!(
                    "expected expression, found {}",
                    other
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| "end of input".to_string())
                ));
                Expr {
                    kind: ExprKind::Ident("<error>".into()),
                    span: start,
                }
            }
        }
    }

    fn parse_array_expr(&mut self) -> Expr {
        let start = self.peek_span();
        self.expect(&Token::LBracket);
        if matches!(self.peek(), Some(Token::RBracket)) {
            let end = self.expect(&Token::RBracket);
            return Expr {
                kind: ExprKind::Array(Vec::new()),
                span: start.to(end),
            };
        }
        let first = self.parse_expr();
        if self.eat(&Token::Semi) {
            let count = self.parse_expr();
            let end = self.expect(&Token::RBracket);
            return Expr {
                kind: ExprKind::ArrayRepeat {
                    value: Box::new(first),
                    count: Box::new(count),
                },
                span: start.to(end),
            };
        }
        let mut items = vec![first];
        while self.eat(&Token::Comma) {
            if matches!(self.peek(), Some(Token::RBracket)) {
                break;
            }
            items.push(self.parse_expr());
        }
        let end = self.expect(&Token::RBracket);
        Expr {
            kind: ExprKind::Array(items),
            span: start.to(end),
        }
    }

    fn parse_when_expr(&mut self) -> Expr {
        let start = self.peek_span();
        self.expect(&Token::When);
        let mut arms = Vec::new();
        let cond = self.parse_expr();
        self.expect(&Token::LBrace);
        let value = self.parse_expr();
        self.expect(&Token::RBrace);
        arms.push((cond, value));
        loop {
            if !self.eat(&Token::Otherwise) {
                self.error("`when` expression used as a value requires a final `otherwise` arm");
                break;
            }
            if self.eat(&Token::When) {
                let cond = self.parse_expr();
                self.expect(&Token::LBrace);
                let value = self.parse_expr();
                self.expect(&Token::RBrace);
                arms.push((cond, value));
            } else {
                self.expect(&Token::LBrace);
                let otherwise = self.parse_expr();
                let end = self.expect(&Token::RBrace);
                return Expr {
                    kind: ExprKind::WhenExpr {
                        arms,
                        otherwise: Box::new(otherwise),
                    },
                    span: start.to(end),
                };
            }
        }
        Expr {
            kind: ExprKind::WhenExpr {
                arms,
                otherwise: Box::new(Expr {
                    kind: ExprKind::Ident("<error>".into()),
                    span: start,
                }),
            },
            span: start,
        }
    }

    fn parse_ident_expr(&mut self, name: String, start: Span) -> Expr {
        // Path: `State::Idle`
        if self.peek() == Some(&Token::ColonColon) {
            let mut segments = vec![name];
            while self.eat(&Token::ColonColon) {
                segments.push(self.expect_ident());
            }
            return Expr {
                kind: ExprKind::Path(segments),
                span: start,
            };
        }
        // Generic instantiation used as a callee: `Reg<u8>(0)`, `Fifo<u8, 16>(...)`
        if self.peek() == Some(&Token::Lt) && self.looks_like_generic_args() {
            self.pos += 1;
            let mut args = Vec::new();
            while !matches!(self.peek(), Some(Token::Gt) | None) {
                args.push(self.parse_type_arg());
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
            let end = self.expect(&Token::Gt);
            return Expr {
                kind: ExprKind::Generic {
                    base: Box::new(Expr {
                        kind: ExprKind::Ident(name),
                        span: start,
                    }),
                    args,
                },
                span: start.to(end),
            };
        }
        // Struct literal: `Write { addr: .., data: .. }` — only when name looks like a type/variant.
        if self.peek() == Some(&Token::LBrace)
            && name.chars().next().is_some_and(|c| c.is_uppercase())
        {
            self.pos += 1;
            let mut fields = Vec::new();
            while !matches!(self.peek(), Some(Token::RBrace) | None) {
                let fname = self.expect_ident();
                self.expect(&Token::Colon);
                let value = self.parse_expr();
                fields.push((fname, value));
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
            let end = self.expect(&Token::RBrace);
            return Expr {
                kind: ExprKind::StructLit { path: name, fields },
                span: start.to(end),
            };
        }
        Expr {
            kind: ExprKind::Ident(name),
            span: start,
        }
    }

    /// Heuristic to distinguish `Reg<u8>(0)` (generic args) from `a < b` (comparison):
    /// looks ahead for a `>` before a statement-ending token.
    fn looks_like_generic_args(&self) -> bool {
        let mut depth = 0i32;
        let mut i = self.pos;
        while let Some((tok, _)) = self.tokens.get(i) {
            match tok {
                Token::Lt => depth += 1,
                Token::Gt => {
                    depth -= 1;
                    if depth == 0 {
                        return true;
                    }
                }
                Token::Semi | Token::LBrace | Token::RBrace => return false,
                _ => {}
            }
            i += 1;
            if i - self.pos > 32 {
                return false;
            }
        }
        false
    }
}

fn arg0_type(mut args: Vec<TypeArg>) -> TypeExpr {
    if args.is_empty() {
        return TypeExpr::Named("<error>".into(), Vec::new());
    }
    match args.remove(0) {
        TypeArg::Type(t) => t,
        TypeArg::Const(_) => TypeExpr::Named("<error>".into(), Vec::new()),
    }
}

fn parse_uint_width(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('u')?;
    rest.parse().ok()
}

fn parse_iint_width(name: &str) -> Option<u32> {
    let rest = name.strip_prefix('i')?;
    rest.parse().ok()
}

/// Splits `clk.rising` / `clk.falling` into the base clock expression and edge.
fn split_edge(expr: Expr, parser: &mut Parser) -> (Expr, Edge) {
    if let ExprKind::Field { receiver, field } = expr.kind {
        let edge = match field.as_str() {
            "rising" => Edge::Rising,
            "falling" => Edge::Falling,
            _ => {
                parser.error(format!("expected `rising` or `falling`, found `{field}`"));
                Edge::Rising
            }
        };
        (*receiver, edge)
    } else {
        parser.error("expected `<clock>.rising` or `<clock>.falling` after `on`");
        (expr, Edge::Rising)
    }
}
