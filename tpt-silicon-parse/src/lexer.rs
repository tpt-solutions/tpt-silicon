use crate::span::Span;
use crate::token::Token;
use logos::Logos;

/// Tokenizes `source`, returning the token stream alongside any lexical errors
/// (invalid characters) found. Lexing never aborts early: unrecognized spans
/// are simply omitted from the successful token stream and recorded as errors,
/// which lets the parser continue as far as possible.
pub fn lex(source: &str) -> (Vec<(Token, Span)>, Vec<Span>) {
    let mut lexer = Token::lexer(source);
    let mut tokens = Vec::new();
    let mut errors = Vec::new();
    while let Some(result) = lexer.next() {
        let span = Span::new(lexer.span().start as u32, lexer.span().end as u32);
        match result {
            Ok(tok) => tokens.push((tok, span)),
            Err(_) => errors.push(span),
        }
    }
    (tokens, errors)
}
