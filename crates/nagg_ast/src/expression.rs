use text_size::TextRange;

use crate::{Identifier, Parameters, Ranged, Suite, TokenKind, TypeHint, impl_ranged};

#[derive(Clone, Debug)]
pub enum Expr {
    /// A name, including `self`, `super`, `true`, `false`, `null`, `assert`
    /// and `preload`.
    Name(Identifier),
    /// Includes a sign directly before the number, so `-2 ** 2` is the power of
    /// a negative number and `- 2 ** 2` is a negated power.
    Number(TextRange),
    String(ExprString),
    /// `$Path/To/Node` or `%UniqueName`
    GetNode(Box<ExprGetNode>),
    Paren(Box<ExprParen>),
    Array(Box<ExprArray>),
    Dictionary(Box<ExprDictionary>),
    Call(Box<ExprCall>),
    Attribute(Box<ExprAttribute>),
    Subscript(Box<ExprSubscript>),
    Unary(Box<ExprUnary>),
    Await(Box<ExprAwait>),
    Binary(Box<ExprBinary>),
    TypeTest(Box<ExprTypeTest>),
    Cast(Box<ExprCast>),
    Ternary(Box<ExprTernary>),
    Lambda(Box<ExprLambda>),
    /// Only valid as an expression statement.
    Assignment(Box<ExprAssignment>),
    /// `var name`, in a `match` pattern.
    PatternBinding(PatternBinding),
    /// `..`, in a `match` pattern.
    PatternRest(TextRange),
    /// `_`, in a `match` pattern.
    PatternWildcard(TextRange),
}

impl Ranged for Expr {
    fn range(&self) -> TextRange {
        match self {
            Self::Number(range) | Self::PatternRest(range) | Self::PatternWildcard(range) => *range,
            Self::Name(node) => node.range,
            Self::String(node) => node.range,
            Self::GetNode(node) => node.range,
            Self::Paren(node) => node.range,
            Self::Array(node) => node.range,
            Self::Dictionary(node) => node.range,
            Self::Call(node) => node.range,
            Self::Attribute(node) => node.range,
            Self::Subscript(node) => node.range,
            Self::Unary(node) => node.range,
            Self::Await(node) => node.range,
            Self::Binary(node) => node.range,
            Self::TypeTest(node) => node.range,
            Self::Cast(node) => node.range,
            Self::Ternary(node) => node.range,
            Self::Lambda(node) => node.range,
            Self::Assignment(node) => node.range,
            Self::PatternBinding(node) => node.range,
        }
    }
}

impl Expr {
    /// The expression inside any number of parentheses.
    pub fn without_parentheses(&self) -> &Expr {
        let mut expression = self;
        while let Self::Paren(paren) = expression {
            expression = &paren.expression;
        }
        expression
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StringKind {
    Regular,
    /// `r"..."`
    Raw,
    /// `&"..."`
    StringName,
    /// `^"..."`
    NodePath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExprString {
    pub range: TextRange,
    pub kind: StringKind,
}

impl ExprString {
    /// The text between the quotes, with its escapes.
    pub fn content<'src>(&self, source: &'src str) -> &'src str {
        let text = &source[self.range];
        let quoted = match self.kind {
            StringKind::Regular => text,
            StringKind::Raw | StringKind::StringName | StringKind::NodePath => &text[1..],
        };
        let is_long = quoted.starts_with("\"\"\"") || quoted.starts_with("'''");
        let quote_length = if is_long { 3 } else { 1 };
        &quoted[quote_length..quoted.len() - quote_length]
    }
}

#[derive(Clone, Debug)]
pub struct ExprGetNode {
    pub range: TextRange,
    pub parts: Vec<NodePathPart>,
}

#[derive(Clone, Copy, Debug)]
pub enum NodePathPart {
    /// A name, `$`, `%` or `/`.
    Token(TextRange),
    String(ExprString),
}

#[derive(Clone, Debug)]
pub struct ExprParen {
    pub range: TextRange,
    pub expression: Expr,
}

#[derive(Clone, Debug)]
pub struct ExprArray {
    pub range: TextRange,
    pub elements: Vec<Expr>,
    pub has_trailing_comma: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictionaryStyle {
    /// `{"key": value}`
    Colon,
    /// `{key = value}`
    Equal,
}

#[derive(Clone, Debug)]
pub struct ExprDictionary {
    pub range: TextRange,
    pub style: DictionaryStyle,
    pub entries: Vec<DictionaryEntry>,
    pub has_trailing_comma: bool,
}

#[derive(Clone, Debug)]
pub struct DictionaryEntry {
    pub range: TextRange,
    pub key: Expr,
    /// Absent for `match` patterns that only test for a key, and for `..`.
    pub value: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct Arguments {
    /// Includes the parentheses.
    pub range: TextRange,
    pub arguments: Vec<Expr>,
    pub has_trailing_comma: bool,
}

#[derive(Clone, Debug)]
pub struct ExprCall {
    pub range: TextRange,
    pub callee: Expr,
    pub arguments: Arguments,
}

#[derive(Clone, Debug)]
pub struct ExprAttribute {
    pub range: TextRange,
    pub value: Expr,
    pub attribute: Identifier,
}

#[derive(Clone, Debug)]
pub struct ExprSubscript {
    pub range: TextRange,
    pub value: Expr,
    /// Position of the `[`.
    pub bracket: TextRange,
    pub index: Expr,
}

/// Whether a number has the same value if a sign directly before it is part of
/// it. Godot reads `+0x20` as 0, and the limits of large numbers depend on the
/// sign.
pub fn can_have_sign(number: &str) -> bool {
    number.len() < 19
        && number.starts_with(|first: char| first.is_ascii_digit())
        && !number.contains(['x', 'X', 'b', 'B'])
}

#[derive(Clone, Debug)]
pub struct ExprUnary {
    pub range: TextRange,
    pub operator: Operator,
    pub operand: Expr,
}

#[derive(Clone, Debug)]
pub struct ExprAwait {
    pub range: TextRange,
    pub value: Expr,
}

/// Operands of one precedence level, such as `a + b - c`.
#[derive(Clone, Debug)]
pub struct ExprBinary {
    pub range: TextRange,
    pub precedence: Precedence,
    pub first: Expr,
    pub rest: Vec<(Operator, Expr)>,
}

/// `value is Type`, possibly repeated.
#[derive(Clone, Debug)]
pub struct ExprTypeTest {
    pub range: TextRange,
    pub value: Expr,
    pub tests: Vec<TypeTest>,
}

#[derive(Clone, Copy, Debug)]
pub struct TypeTest {
    /// Whether this is `is not`.
    pub is_negated: bool,
    pub type_hint: TypeHint,
}

/// `value as Type`, possibly repeated.
#[derive(Clone, Debug)]
pub struct ExprCast {
    pub range: TextRange,
    pub value: Expr,
    pub types: Vec<TypeHint>,
}

#[derive(Clone, Debug)]
pub struct ExprTernary {
    pub range: TextRange,
    pub body: Expr,
    pub test: Expr,
    pub orelse: Expr,
}

#[derive(Clone, Debug)]
pub struct ExprLambda {
    pub range: TextRange,
    pub name: Option<Identifier>,
    pub parameters: Parameters,
    pub returns: Option<TypeHint>,
    /// End of the `:` that ends the header.
    pub header_end: text_size::TextSize,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub struct ExprAssignment {
    pub range: TextRange,
    pub target: Expr,
    pub operator: Operator,
    pub value: Expr,
}

#[derive(Clone, Copy, Debug)]
pub struct PatternBinding {
    pub range: TextRange,
    pub name: Identifier,
}

impl_ranged!(
    ExprString,
    ExprParen,
    ExprArray,
    ExprDictionary,
    DictionaryEntry,
    Arguments,
    ExprCall,
    ExprAttribute,
    ExprSubscript,
    ExprUnary,
    ExprAwait,
    ExprBinary,
    ExprTypeTest,
    ExprCast,
    ExprTernary,
    ExprLambda,
    ExprAssignment,
    PatternBinding,
);

/// An operator and where it is written. `not in` spans both words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operator {
    pub kind: OperatorKind,
    pub range: TextRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorKind {
    Token(TokenKind),
    NotIn,
}

impl OperatorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Token(kind) => kind.name(),
            Self::NotIn => "not in",
        }
    }

    pub fn is_sign(self) -> bool {
        matches!(self, Self::Token(TokenKind::Plus | TokenKind::Minus))
    }
}

/// How tightly an operator binds, loosest first. This is Godot's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precedence {
    None,
    Assignment,
    Cast,
    Ternary,
    LogicOr,
    LogicAnd,
    LogicNot,
    ContentTest,
    Comparison,
    BitOr,
    BitXor,
    BitAnd,
    BitShift,
    AdditionSubtraction,
    Factor,
    Sign,
    BitNot,
    Power,
    TypeTest,
    Await,
    Call,
    Attribute,
    Subscript,
    Primary,
}

impl Precedence {
    /// Precedence of `kind` where it follows an operand.
    pub fn of_infix(kind: TokenKind) -> Self {
        match kind {
            TokenKind::Equal
            | TokenKind::PlusEqual
            | TokenKind::MinusEqual
            | TokenKind::StarEqual
            | TokenKind::StarStarEqual
            | TokenKind::SlashEqual
            | TokenKind::PercentEqual
            | TokenKind::LessLessEqual
            | TokenKind::GreaterGreaterEqual
            | TokenKind::AmpersandEqual
            | TokenKind::PipeEqual
            | TokenKind::CaretEqual => Self::Assignment,
            TokenKind::As => Self::Cast,
            TokenKind::If => Self::Ternary,
            TokenKind::Or | TokenKind::PipePipe => Self::LogicOr,
            TokenKind::And | TokenKind::AmpersandAmpersand => Self::LogicAnd,
            TokenKind::Not | TokenKind::In => Self::ContentTest,
            TokenKind::Less
            | TokenKind::LessEqual
            | TokenKind::Greater
            | TokenKind::GreaterEqual
            | TokenKind::EqualEqual
            | TokenKind::BangEqual => Self::Comparison,
            TokenKind::Pipe => Self::BitOr,
            TokenKind::Caret => Self::BitXor,
            TokenKind::Ampersand => Self::BitAnd,
            TokenKind::LessLess | TokenKind::GreaterGreater => Self::BitShift,
            TokenKind::Plus | TokenKind::Minus => Self::AdditionSubtraction,
            TokenKind::Star | TokenKind::Slash | TokenKind::Percent => Self::Factor,
            TokenKind::StarStar => Self::Power,
            TokenKind::Is => Self::TypeTest,
            TokenKind::ParenOpen => Self::Call,
            TokenKind::Period => Self::Attribute,
            TokenKind::BracketOpen => Self::Subscript,
            _ => Self::None,
        }
    }

    /// The next tighter level, which a right operand has to reach.
    #[must_use]
    pub fn next(self) -> Self {
        const LEVELS: [Precedence; 24] = [
            Precedence::None,
            Precedence::Assignment,
            Precedence::Cast,
            Precedence::Ternary,
            Precedence::LogicOr,
            Precedence::LogicAnd,
            Precedence::LogicNot,
            Precedence::ContentTest,
            Precedence::Comparison,
            Precedence::BitOr,
            Precedence::BitXor,
            Precedence::BitAnd,
            Precedence::BitShift,
            Precedence::AdditionSubtraction,
            Precedence::Factor,
            Precedence::Sign,
            Precedence::BitNot,
            Precedence::Power,
            Precedence::TypeTest,
            Precedence::Await,
            Precedence::Call,
            Precedence::Attribute,
            Precedence::Subscript,
            Precedence::Primary,
        ];
        LEVELS[(self as usize + 1).min(LEVELS.len() - 1)]
    }
}
