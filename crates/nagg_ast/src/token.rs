use text_size::TextRange;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub range: TextRange,
}

macro_rules! token_kinds {
    ($($(#[$attribute:meta])* $kind:ident => $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum TokenKind {
            $($(#[$attribute])* $kind,)*
        }

        impl TokenKind {
            /// The token as it is written, or a description for tokens whose
            /// text varies.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$kind => $name,)*
                }
            }
        }
    };
}

token_kinds! {
    Annotation => "annotation",
    Identifier => "identifier",
    /// `true`, `false` or `null`
    Literal => "literal",
    Number => "number",
    String => "string",

    Less => "<",
    LessEqual => "<=",
    Greater => ">",
    GreaterEqual => ">=",
    EqualEqual => "==",
    BangEqual => "!=",

    And => "and",
    Or => "or",
    Not => "not",
    AmpersandAmpersand => "&&",
    PipePipe => "||",
    Bang => "!",

    Ampersand => "&",
    Pipe => "|",
    Tilde => "~",
    Caret => "^",
    LessLess => "<<",
    GreaterGreater => ">>",

    Plus => "+",
    Minus => "-",
    Star => "*",
    StarStar => "**",
    Slash => "/",
    Percent => "%",

    Equal => "=",
    PlusEqual => "+=",
    MinusEqual => "-=",
    StarEqual => "*=",
    StarStarEqual => "**=",
    SlashEqual => "/=",
    PercentEqual => "%=",
    LessLessEqual => "<<=",
    GreaterGreaterEqual => ">>=",
    AmpersandEqual => "&=",
    PipeEqual => "|=",
    CaretEqual => "^=",

    If => "if",
    Elif => "elif",
    Else => "else",
    For => "for",
    While => "while",
    Break => "break",
    Continue => "continue",
    Pass => "pass",
    Return => "return",
    Match => "match",
    When => "when",

    As => "as",
    Assert => "assert",
    Await => "await",
    Breakpoint => "breakpoint",
    Class => "class",
    ClassName => "class_name",
    Const => "const",
    Enum => "enum",
    Extends => "extends",
    Func => "func",
    In => "in",
    Is => "is",
    Namespace => "namespace",
    Preload => "preload",
    SelfKeyword => "self",
    Signal => "signal",
    Static => "static",
    Super => "super",
    Trait => "trait",
    Var => "var",
    Void => "void",
    Yield => "yield",

    BracketOpen => "[",
    BracketClose => "]",
    BraceOpen => "{",
    BraceClose => "}",
    ParenOpen => "(",
    ParenClose => ")",
    Comma => ",",
    Semicolon => ";",
    Period => ".",
    PeriodPeriod => "..",
    Ellipsis => "...",
    Colon => ":",
    Dollar => "$",
    Arrow => "->",
    Underscore => "_",

    /// The end of a logical line.
    Newline => "newline",
    Indent => "indent",
    Dedent => "dedent",

    ConstPi => "PI",
    ConstTau => "TAU",
    ConstInf => "INF",
    ConstNan => "NAN",

    EndOfFile => "end of file",
}

impl TokenKind {
    pub fn from_keyword(text: &str) -> Option<Self> {
        Some(match text {
            "and" => Self::And,
            "as" => Self::As,
            "assert" => Self::Assert,
            "await" => Self::Await,
            "break" => Self::Break,
            "breakpoint" => Self::Breakpoint,
            "class" => Self::Class,
            "class_name" => Self::ClassName,
            "const" => Self::Const,
            "continue" => Self::Continue,
            "elif" => Self::Elif,
            "else" => Self::Else,
            "enum" => Self::Enum,
            "extends" => Self::Extends,
            "false" | "null" | "true" => Self::Literal,
            "for" => Self::For,
            "func" => Self::Func,
            "if" => Self::If,
            "in" => Self::In,
            "is" => Self::Is,
            "match" => Self::Match,
            "namespace" => Self::Namespace,
            "not" => Self::Not,
            "or" => Self::Or,
            "pass" => Self::Pass,
            "preload" => Self::Preload,
            "return" => Self::Return,
            "self" => Self::SelfKeyword,
            "signal" => Self::Signal,
            "static" => Self::Static,
            "super" => Self::Super,
            "trait" => Self::Trait,
            "var" => Self::Var,
            "void" => Self::Void,
            "when" => Self::When,
            "while" => Self::While,
            "yield" => Self::Yield,
            "INF" => Self::ConstInf,
            "NAN" => Self::ConstNan,
            "PI" => Self::ConstPi,
            "TAU" => Self::ConstTau,
            _ => return None,
        })
    }

    /// Whether the token can be used as a name. Godot allows a few keywords
    /// because its own API uses them, such as `String.match()`.
    pub fn is_identifier(self) -> bool {
        matches!(
            self,
            Self::Identifier
                | Self::Match
                | Self::When
                | Self::ConstPi
                | Self::ConstInf
                | Self::ConstNan
                | Self::ConstTau
        )
    }

    /// Whether the token can be used in a node path or after a `.`, where most
    /// keywords are ordinary names.
    pub fn is_node_name(self) -> bool {
        self.is_identifier()
            || matches!(
                self,
                Self::And
                    | Self::As
                    | Self::Assert
                    | Self::Await
                    | Self::Break
                    | Self::Breakpoint
                    | Self::ClassName
                    | Self::Class
                    | Self::Const
                    | Self::Continue
                    | Self::Elif
                    | Self::Else
                    | Self::Enum
                    | Self::Extends
                    | Self::For
                    | Self::Func
                    | Self::If
                    | Self::In
                    | Self::Is
                    | Self::Namespace
                    | Self::Not
                    | Self::Or
                    | Self::Pass
                    | Self::Preload
                    | Self::Return
                    | Self::SelfKeyword
                    | Self::Signal
                    | Self::Static
                    | Self::Super
                    | Self::Trait
                    | Self::Underscore
                    | Self::Var
                    | Self::Void
                    | Self::While
                    | Self::Yield
            )
    }

    pub fn is_statement_end(self) -> bool {
        matches!(self, Self::Newline | Self::Semicolon | Self::EndOfFile)
    }
}
