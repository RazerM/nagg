macro_rules! declare_rules {
    ($($rule:ident => $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Rule {
            $($rule,)*
        }

        impl Rule {
            pub const ALL: &'static [Rule] = &[$(Rule::$rule,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$rule => $name,)*
                }
            }
        }
    };
}

declare_rules! {
    // Names
    FunctionName => "function-name",
    ClassName => "class-name",
    SubClassName => "sub-class-name",
    SignalName => "signal-name",
    ClassVariableName => "class-variable-name",
    ClassLoadVariableName => "class-load-variable-name",
    FunctionVariableName => "function-variable-name",
    FunctionPreloadVariableName => "function-preload-variable-name",
    FunctionArgumentName => "function-argument-name",
    LoopVariableName => "loop-variable-name",
    EnumName => "enum-name",
    EnumElementName => "enum-element-name",
    ConstantName => "constant-name",
    LoadConstantName => "load-constant-name",
    // Basic
    DuplicatedLoad => "duplicated-load",
    DuplicatedName => "duplicated-name",
    ExpressionNotAssigned => "expression-not-assigned",
    UnnecessaryPass => "unnecessary-pass",
    UnusedArgument => "unused-argument",
    UnusedVariable => "unused-variable",
    ComparisonWithItself => "comparison-with-itself",
    NotInLoop => "not-in-loop",
    UnknownAnnotation => "unknown-annotation",
    AnnotationArgumentsNumber => "annotation-arguments-number",
    DuplicatedAnnotation => "duplicated-annotation",
    MisplacedAnnotation => "misplaced-annotation",
    MisplacedExtends => "misplaced-extends",
    // Class
    ClassDefinitionsOrder => "class-definitions-order",
    // Design
    MaxReturns => "max-returns",
    MaxPublicMethods => "max-public-methods",
    FunctionArgumentsNumber => "function-arguments-number",
    // Format
    MaxFileLines => "max-file-lines",
    TrailingWhitespace => "trailing-whitespace",
    MaxLineLength => "max-line-length",
    MixedTabsAndSpaces => "mixed-tabs-and-spaces",
    InconsistentIndentation => "inconsistent-indentation",
    // Miscellaneous
    NoElifReturn => "no-elif-return",
    NoElseReturn => "no-else-return",
    // Comments
    InvalidSuppressionComment => "invalid-suppression-comment",
    UnusedSuppressionComment => "unused-suppression-comment",
}

impl Rule {
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|rule| rule.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSet(u64);

impl RuleSet {
    pub fn all() -> Self {
        const { assert!(Rule::ALL.len() <= 64) };
        Self(
            Rule::ALL
                .iter()
                .fold(0, |bits, rule| bits | Self::bit(*rule)),
        )
    }

    fn bit(rule: Rule) -> u64 {
        1 << rule as u8
    }

    pub fn contains(self, rule: Rule) -> bool {
        self.0 & Self::bit(rule) != 0
    }

    pub fn remove(&mut self, rule: Rule) {
        self.0 &= !Self::bit(rule);
    }
}
