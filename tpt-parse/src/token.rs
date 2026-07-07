use logos::Logos;

#[derive(Logos, Debug, Clone, PartialEq)]
#[logos(skip r"[ \t\r\n\f]+")]
#[logos(skip r"//[^\n]*")]
#[logos(skip r"/\*([^*]|\*[^/])*\*/")]
#[logos(skip r"`[A-Za-z_][A-Za-z0-9_]*[^\n]*")] // `include, `define, `ifdef, ... treated as skipped directives
pub enum Token {
    // ---- Structural keywords ----
    #[token("module")]
    Module,
    #[token("endmodule")]
    EndModule,
    #[token("interface")]
    Interface,
    #[token("endinterface")]
    EndInterface,
    #[token("modport")]
    Modport,
    #[token("class")]
    Class,
    #[token("endclass")]
    EndClass,
    #[token("extends")]
    Extends,
    #[token("new")]
    New,
    #[token("package")]
    Package,
    #[token("endpackage")]
    EndPackage,

    // ---- Data types ----
    #[token("input")]
    Input,
    #[token("output")]
    Output,
    #[token("inout")]
    Inout,
    #[token("wire")]
    Wire,
    #[token("reg")]
    Reg,
    #[token("logic")]
    Logic,
    #[token("bit")]
    Bit,
    #[token("byte")]
    Byte,
    #[token("integer")]
    Integer,
    #[token("int")]
    Int,
    #[token("real")]
    Real,
    #[token("time")]
    Time,
    #[token("genvar")]
    Genvar,
    #[token("signed")]
    Signed,
    #[token("unsigned")]
    Unsigned,
    #[token("typedef")]
    Typedef,
    #[token("enum")]
    Enum,
    #[token("struct")]
    Struct,
    #[token("packed")]
    Packed,
    #[token("automatic")]
    Automatic,
    #[token("parameter")]
    Parameter,
    #[token("localparam")]
    LocalParam,

    // ---- Statements / procedural ----
    #[token("assign")]
    Assign,
    #[token("always")]
    Always,
    #[token("always_comb")]
    AlwaysComb,
    #[token("always_ff")]
    AlwaysFF,
    #[token("always_latch")]
    AlwaysLatch,
    #[token("initial")]
    Initial,
    #[token("final")]
    Final,
    #[token("begin")]
    Begin,
    #[token("end")]
    End,
    #[token("if")]
    If,
    #[token("else")]
    Else,
    #[token("case")]
    Case,
    #[token("casex")]
    CaseX,
    #[token("casez")]
    CaseZ,
    #[token("endcase")]
    EndCase,
    #[token("default")]
    Default,
    #[token("for")]
    For,
    #[token("while")]
    While,
    #[token("repeat")]
    Repeat,
    #[token("forever")]
    Forever,
    #[token("generate")]
    Generate,
    #[token("endgenerate")]
    EndGenerate,
    #[token("function")]
    Function,
    #[token("endfunction")]
    EndFunction,
    #[token("task")]
    Task,
    #[token("endtask")]
    EndTask,
    #[token("return")]
    Return,
    #[token("posedge")]
    Posedge,
    #[token("negedge")]
    Negedge,
    #[token("disable")]
    Disable,
    #[token("void")]
    Void,

    // ---- Assertions ----
    #[token("assert")]
    Assert,
    #[token("assume")]
    Assume,
    #[token("cover")]
    Cover,
    #[token("property")]
    Property,
    #[token("endproperty")]
    EndProperty,

    // ---- Identifiers and literals ----
    #[regex(r"[A-Za-z_][A-Za-z0-9_$]*", |lex| lex.slice().to_string())]
    Ident(String),

    #[regex(r"\\[^\s]+", |lex| lex.slice()[1..].to_string())]
    EscapedIdent(String),

    #[regex(r"\$[A-Za-z_][A-Za-z0-9_$]*", |lex| lex.slice().to_string())]
    SysIdent(String),

    /// Any Verilog number: unsized decimal, sized `8'hFF`, `4'b10x1`, `'d10`, etc.
    /// Kept as the raw text and parsed later so all radix/x/z/? forms round-trip.
    #[regex(r"[0-9][0-9_]*'[sS]?[bBoOdDhH][0-9a-fA-FxXzZ?_]+", |lex| lex.slice().to_string())]
    #[regex(r"'[sS]?[bBoOdDhH][0-9a-fA-FxXzZ?_]+", |lex| lex.slice().to_string())]
    #[regex(r"[0-9][0-9_]*\.[0-9][0-9_]*([eE][+-]?[0-9]+)?", |lex| lex.slice().to_string())]
    #[regex(r"[0-9][0-9_]*", |lex| lex.slice().to_string())]
    Number(String),

    #[regex(r#""([^"\\]|\\.)*""#, |lex| lex.slice().to_string())]
    StringLit(String),

    // ---- Punctuation ----
    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
    #[token("[")]
    LBracket,
    #[token("]")]
    RBracket,
    #[token(",")]
    Comma,
    #[token(";")]
    Semi,
    #[token(":")]
    Colon,
    #[token("::")]
    ColonColon,
    #[token(".")]
    Dot,
    #[token("@")]
    At,
    #[token("#")]
    Hash,
    #[token("?")]
    Question,

    #[token("+:")]
    PlusColon,
    #[token("-:")]
    MinusColon,

    #[token("==")]
    EqEq,
    #[token("!=")]
    Ne,
    #[token("===")]
    CaseEq,
    #[token("!==")]
    CaseNe,
    #[token("<=")]
    Le,
    #[token(">=")]
    Ge,
    #[token("&&")]
    AndAnd,
    #[token("||")]
    OrOr,
    #[token("<<<")]
    ShlArith,
    #[token(">>>")]
    ShrArith,
    #[token("<<")]
    Shl,
    #[token(">>")]
    Shr,
    #[token("<")]
    Lt,
    #[token(">")]
    Gt,
    #[token("!")]
    Bang,
    #[token("~&")]
    TildeAmp,
    #[token("~|")]
    TildePipe,
    #[token("~^")]
    TildeCaret,
    #[token("^~")]
    CaretTilde,
    #[token("~")]
    Tilde,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("*")]
    Star,
    #[token("/")]
    Slash,
    #[token("%")]
    Percent,
    #[token("**")]
    StarStar,
    #[token("=")]
    Eq,
    #[token("&")]
    Amp,
    #[token("|")]
    Pipe,
    #[token("^")]
    Caret,
}

impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::Ident(s) => write!(f, "identifier `{s}`"),
            Token::EscapedIdent(s) => write!(f, "identifier `\\{s}`"),
            Token::SysIdent(s) => write!(f, "system identifier `{s}`"),
            Token::Number(s) => write!(f, "number `{s}`"),
            Token::StringLit(s) => write!(f, "string {s}"),
            other => write!(f, "{other:?}"),
        }
    }
}
