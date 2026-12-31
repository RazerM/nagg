use std::fmt;

macro_rules! declare_rules {
    ($($category:ident => $category_name:literal { $($rule:ident => $name:literal,)* })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Rule {
            $($($rule,)*)*
        }

        impl Rule {
            pub const ALL: &'static [Rule] = &[$($(Rule::$rule,)*)*];

            pub fn name(self) -> &'static str {
                match self {
                    $($(Self::$rule => $name,)*)*
                }
            }

            pub fn category(self) -> Category {
                match self {
                    $($(Self::$rule)|* => Category::$category,)*
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Category {
            $($category,)*
        }

        impl Category {
            pub const ALL: &'static [Category] = &[$(Category::$category,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$category => $category_name,)*
                }
            }
        }
    };
}

declare_rules! {
    Correctness => "correctness" {
        AnnotationArgumentsNumber => "annotation-arguments-number",
        DuplicatedAnnotation => "duplicated-annotation",
        DuplicatedName => "duplicated-name",
        InconsistentIndentation => "inconsistent-indentation",
        MisplacedAnnotation => "misplaced-annotation",
        MisplacedExtends => "misplaced-extends",
        MissingPreload => "missing-preload",
        NotInLoop => "not-in-loop",
        ShadowedClass => "shadowed-class",
        UnknownAnnotation => "unknown-annotation",
    }
    Suspicious => "suspicious" {
        ComparisonWithItself => "comparison-with-itself",
        ExpressionNotAssigned => "expression-not-assigned",
        InvalidSuppressionComment => "invalid-suppression-comment",
        LoopMutation => "loop-mutation",
        UnreachableCode => "unreachable-code",
        UnusedArgument => "unused-argument",
        UnusedSuppressionComment => "unused-suppression-comment",
        UnusedVariable => "unused-variable",
    }
    Style => "style" {
        ClassLoadVariableName => "class-load-variable-name",
        ClassName => "class-name",
        ClassVariableName => "class-variable-name",
        ConstantName => "constant-name",
        EnumElementName => "enum-element-name",
        EnumName => "enum-name",
        FunctionArgumentName => "function-argument-name",
        FunctionName => "function-name",
        FunctionPreloadVariableName => "function-preload-variable-name",
        FunctionVariableName => "function-variable-name",
        LoadConstantName => "load-constant-name",
        LoopVariableName => "loop-variable-name",
        NeedlessBool => "needless-bool",
        NegatedEquality => "negated-equality",
        NegatedIn => "negated-in",
        NegatedIs => "negated-is",
        SignalName => "signal-name",
        SubClassName => "sub-class-name",
        UnnecessaryKeys => "unnecessary-keys",
        UnnecessaryPass => "unnecessary-pass",
    }
    Formatting => "formatting" {
        MaxLineLength => "max-line-length",
        MixedTabsAndSpaces => "mixed-tabs-and-spaces",
        TrailingWhitespace => "trailing-whitespace",
    }
    Pedantic => "pedantic" {
        AssertWithEffect => "assert-with-effect",
        ClassDefinitionsOrder => "class-definitions-order",
        DuplicatedLoad => "duplicated-load",
        NoElifReturn => "no-elif-return",
        NoElseReturn => "no-else-return",
        SignalAsString => "signal-as-string",
        UncheckedOpen => "unchecked-open",
    }
    Restriction => "restriction" {
        FunctionArgumentsNumber => "function-arguments-number",
        MaxFileLines => "max-file-lines",
        MaxPublicMethods => "max-public-methods",
        MaxReturns => "max-returns",
        PrintCall => "print-call",
    }
}

impl Rule {
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|rule| rule.name() == name)
    }
}

impl Category {
    pub fn is_on_by_default(self) -> bool {
        match self {
            Self::Correctness | Self::Suspicious | Self::Style => true,
            Self::Formatting | Self::Pedantic | Self::Restriction => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuleSelector {
    All,
    Category(Category),
    Rule(Rule),
}

impl RuleSelector {
    pub fn from_name(name: &str) -> Option<Self> {
        if name == "ALL" {
            return Some(Self::All);
        }
        Category::ALL
            .iter()
            .find(|category| category.name() == name)
            .map(|category| Self::Category(*category))
            .or_else(|| Rule::from_name(name).map(Self::Rule))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Category(category) => category.name(),
            Self::Rule(rule) => rule.name(),
        }
    }

    fn matches(self, rule: Rule) -> bool {
        match self {
            Self::All => true,
            Self::Category(category) => rule.category() == category,
            Self::Rule(other) => rule == other,
        }
    }

    fn specificity(self) -> u8 {
        match self {
            Self::All => 0,
            Self::Category(_) => 1,
            Self::Rule(_) => 2,
        }
    }
}

impl fmt::Debug for RuleSelector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.name(), formatter)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RuleSet(u64);

impl RuleSet {
    pub fn empty() -> Self {
        Self(0)
    }

    pub fn all() -> Self {
        Rule::ALL.iter().copied().collect()
    }

    fn bit(rule: Rule) -> u64 {
        const { assert!(Rule::ALL.len() <= 64) };
        1 << rule as u8
    }

    pub fn contains(self, rule: Rule) -> bool {
        self.0 & Self::bit(rule) != 0
    }

    pub fn insert(&mut self, rule: Rule) {
        self.0 |= Self::bit(rule);
    }

    pub fn remove(&mut self, rule: Rule) {
        self.0 &= !Self::bit(rule);
    }

    /// Adds `selected` rules and removes `ignored` ones. When both match a
    /// rule, the more specific selector wins; on a tie, `ignored` wins.
    pub fn update(&mut self, selected: &[RuleSelector], ignored: &[RuleSelector]) {
        for rule in Rule::ALL {
            let specificity = |selectors: &[RuleSelector]| {
                selectors
                    .iter()
                    .filter(|selector| selector.matches(*rule))
                    .map(|selector| selector.specificity())
                    .max()
            };
            let selected = specificity(selected);
            let ignored = specificity(ignored);
            if selected > ignored {
                self.insert(*rule);
            } else if ignored.is_some() {
                self.remove(*rule);
            }
        }
    }
}

impl Default for RuleSet {
    fn default() -> Self {
        Rule::ALL
            .iter()
            .copied()
            .filter(|rule| rule.category().is_on_by_default())
            .collect()
    }
}

impl FromIterator<Rule> for RuleSet {
    fn from_iter<I: IntoIterator<Item = Rule>>(rules: I) -> Self {
        let mut set = Self::empty();
        for rule in rules {
            set.insert(rule);
        }
        set
    }
}

impl fmt::Debug for RuleSet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rules = Rule::ALL.iter().filter(|rule| self.contains(**rule));
        formatter
            .debug_set()
            .entries(rules.map(|rule| rule.name()))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rules_have_a_hyphen_in_their_name() {
        for rule in Rule::ALL {
            assert!(rule.name().contains('-'), "{}", rule.name());
        }
        for category in Category::ALL {
            assert!(!category.name().contains('-'), "{}", category.name());
        }
    }

    #[test]
    fn specific_selectors_win() {
        let selectors = |names: &[&str]| -> Vec<RuleSelector> {
            names
                .iter()
                .map(|name| RuleSelector::from_name(name).unwrap())
                .collect()
        };
        let mut rules = RuleSet::default();

        rules.update(
            &selectors(&["restriction", "ALL"]),
            &selectors(&["style", "restriction"]),
        );

        assert!(rules.contains(Rule::UnusedVariable));
        assert!(!rules.contains(Rule::MaxReturns));
        assert!(!rules.contains(Rule::UnnecessaryPass));

        rules.update(&selectors(&["max-returns"]), &selectors(&["restriction"]));

        assert!(rules.contains(Rule::MaxReturns));
        assert!(!rules.contains(Rule::MaxFileLines));
    }
}
