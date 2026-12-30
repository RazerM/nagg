use text_size::{TextRange, TextSize};

use crate::{
    Arguments, Expr, ExprString, Identifier, Ranged, TypeAnnotation, TypeHint, impl_ranged,
};

#[derive(Clone, Debug)]
pub enum Stmt {
    /// `@name` or `@name(...)`. Applies to the next statement that isn't an
    /// annotation, unless it is standalone such as `@export_group`.
    Annotation(StmtAnnotation),
    Pass(TextRange),
    Break(TextRange),
    Continue(TextRange),
    Breakpoint(TextRange),
    /// Includes assignments, and strings used as comments at class level.
    Expr(StmtExpr),
    Return(StmtReturn),
    Var(Box<StmtVar>),
    Const(Box<StmtConst>),
    Signal(StmtSignal),
    Enum(StmtEnum),
    Extends(StmtExtends),
    ClassName(StmtClassName),
    Class(StmtClass),
    Function(Box<StmtFunction>),
    If(StmtIf),
    While(StmtWhile),
    For(StmtFor),
    Match(StmtMatch),
}

impl Ranged for Stmt {
    fn range(&self) -> TextRange {
        match self {
            Self::Pass(range)
            | Self::Break(range)
            | Self::Continue(range)
            | Self::Breakpoint(range) => *range,
            Self::Annotation(node) => node.range,
            Self::Expr(node) => node.range,
            Self::Return(node) => node.range,
            Self::Var(node) => node.range,
            Self::Const(node) => node.range,
            Self::Signal(node) => node.range,
            Self::Enum(node) => node.range,
            Self::Extends(node) => node.range,
            Self::ClassName(node) => node.range,
            Self::Class(node) => node.range,
            Self::Function(node) => node.range,
            Self::If(node) => node.range,
            Self::While(node) => node.range,
            Self::For(node) => node.range,
            Self::Match(node) => node.range,
        }
    }
}

/// The body of a block, after its header's `:`. It has at least one statement.
#[derive(Clone, Debug)]
pub struct Suite {
    pub range: TextRange,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct StmtAnnotation {
    pub range: TextRange,
    /// The name without its `@`.
    pub name: Identifier,
    pub arguments: Option<Arguments>,
}

#[derive(Clone, Debug)]
pub struct StmtExpr {
    pub range: TextRange,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct StmtReturn {
    pub range: TextRange,
    pub value: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct StmtVar {
    pub range: TextRange,
    pub is_static: bool,
    pub name: Identifier,
    pub annotation: Option<TypeAnnotation>,
    pub value: Option<Expr>,
    pub property: Option<Property>,
}

#[derive(Clone, Debug)]
pub struct Property {
    pub range: TextRange,
    pub kind: PropertyKind,
}

#[derive(Clone, Debug)]
pub enum PropertyKind {
    /// `set = _set_value, get = _get_value`
    Delegates {
        /// Whether the delegates are on the same line as the `:`.
        is_inline: bool,
        delegates: Vec<PropertyDelegate>,
    },
    /// `set(value):` and `get:` with bodies.
    Accessors(Vec<PropertyAccessor>),
}

#[derive(Clone, Copy, Debug)]
pub struct PropertyDelegate {
    pub range: TextRange,
    pub kind: AccessorKind,
    pub function: Identifier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessorKind {
    Get,
    Set,
}

#[derive(Clone, Debug)]
pub struct PropertyAccessor {
    pub range: TextRange,
    pub kind: AccessorKind,
    /// The parameter of a setter.
    pub parameter: Option<Identifier>,
    /// Whether a getter is written as `get():`.
    pub has_parentheses: bool,
    pub header_end: TextSize,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub struct StmtConst {
    pub range: TextRange,
    pub name: Identifier,
    pub annotation: Option<TypeAnnotation>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct StmtSignal {
    pub range: TextRange,
    pub name: Identifier,
    pub parameters: Option<Parameters>,
}

#[derive(Clone, Debug)]
pub struct StmtEnum {
    pub range: TextRange,
    pub name: Option<Identifier>,
    /// From the `{` to the `}`.
    pub body_range: TextRange,
    pub elements: Vec<EnumElement>,
    pub has_trailing_comma: bool,
}

#[derive(Clone, Debug)]
pub struct EnumElement {
    pub range: TextRange,
    pub name: Identifier,
    pub value: Option<Expr>,
}

/// What a class extends, such as `Node`, `"base.gd"` or `"base.gd".Inner`.
#[derive(Clone, Debug)]
pub struct Superclass {
    pub range: TextRange,
    pub path: Option<ExprString>,
    pub names: Vec<Identifier>,
}

#[derive(Clone, Debug)]
pub struct StmtExtends {
    pub range: TextRange,
    pub superclass: Superclass,
}

#[derive(Clone, Debug)]
pub struct StmtClassName {
    pub range: TextRange,
    pub name: Identifier,
    pub superclass: Option<Superclass>,
}

#[derive(Clone, Debug)]
pub struct StmtClass {
    pub range: TextRange,
    pub name: Identifier,
    pub superclass: Option<Superclass>,
    pub header_end: TextSize,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub struct Parameters {
    /// Includes the parentheses.
    pub range: TextRange,
    pub parameters: Vec<Parameter>,
    pub has_trailing_comma: bool,
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub range: TextRange,
    /// Whether this is `...name`.
    pub is_rest: bool,
    pub name: Identifier,
    pub annotation: Option<TypeAnnotation>,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct StmtFunction {
    pub range: TextRange,
    pub is_static: bool,
    pub name: Identifier,
    pub parameters: Parameters,
    pub returns: Option<TypeHint>,
    pub header_end: TextSize,
    /// Absent for abstract functions.
    pub body: Option<Suite>,
}

#[derive(Clone, Debug)]
pub struct StmtIf {
    pub range: TextRange,
    /// The `if` branch, then every `elif`, then `else`.
    pub branches: Vec<IfBranch>,
}

#[derive(Clone, Debug)]
pub struct IfBranch {
    pub range: TextRange,
    /// Absent for `else`.
    pub test: Option<Expr>,
    pub header_end: TextSize,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub struct StmtWhile {
    pub range: TextRange,
    pub test: Expr,
    pub header_end: TextSize,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub struct StmtFor {
    pub range: TextRange,
    pub variable: Identifier,
    pub type_hint: Option<TypeHint>,
    pub iterable: Expr,
    pub header_end: TextSize,
    pub body: Suite,
}

#[derive(Clone, Debug)]
pub struct StmtMatch {
    pub range: TextRange,
    pub subject: Expr,
    pub header_end: TextSize,
    pub body: Vec<MatchItem>,
}

#[derive(Clone, Debug)]
pub enum MatchItem {
    Annotation(StmtAnnotation),
    /// A placeholder where a branch is expected.
    Pass(TextRange),
    Branch(MatchBranch),
}

impl Ranged for MatchItem {
    fn range(&self) -> TextRange {
        match self {
            Self::Annotation(node) => node.range,
            Self::Pass(range) => *range,
            Self::Branch(node) => node.range,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MatchBranch {
    pub range: TextRange,
    pub patterns: Vec<Expr>,
    pub guard: Option<Expr>,
    pub header_end: TextSize,
    pub body: Suite,
}

impl_ranged!(
    Suite,
    StmtAnnotation,
    StmtExpr,
    StmtReturn,
    StmtVar,
    Property,
    PropertyDelegate,
    PropertyAccessor,
    StmtConst,
    StmtSignal,
    StmtEnum,
    EnumElement,
    Superclass,
    StmtExtends,
    StmtClassName,
    StmtClass,
    Parameters,
    Parameter,
    StmtFunction,
    StmtIf,
    IfBranch,
    StmtWhile,
    StmtFor,
    StmtMatch,
    MatchBranch,
);
