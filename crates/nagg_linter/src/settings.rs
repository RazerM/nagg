//! Linter settings. Individual rule options use gdtoolkit's defaults.

use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::{Rule, RuleSet};

const PASCAL_CASE: &str = "([A-Z][a-z0-9]*)+";
const PRIVATE_SNAKE_CASE: &str = "_?[a-z][a-z0-9]*(_[a-z0-9]+)*";
const PRIVATE_UPPER_SNAKE_CASE: &str = "_?[A-Z][A-Z0-9]*(_[A-Z0-9]+)*";

/// Sections of a class in the order that `class-definitions-order` expects.
pub const DEFAULT_CLASS_DEFINITIONS_ORDER: [&str; 14] = [
    "tools",
    "classnames",
    "extends",
    "docstrings",
    "signals",
    "enums",
    "consts",
    "staticvars",
    "exports",
    "pubvars",
    "prvvars",
    "onreadypubvars",
    "onreadyprvvars",
    "others",
];

#[derive(Clone, Debug)]
pub struct Settings {
    pub rules: RuleSet,
    /// Shared so cloned settings reuse compiled patterns.
    pub name_patterns: Arc<NamePatterns>,
    pub class_definitions_order: Vec<String>,
    pub max_returns: usize,
    pub max_public_methods: usize,
    pub max_function_arguments: usize,
    pub max_file_lines: usize,
    pub max_line_length: usize,
    /// How many characters a tab counts as for `max-line-length`.
    pub tab_characters: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            rules: RuleSet::default(),
            name_patterns: Arc::default(),
            class_definitions_order: DEFAULT_CLASS_DEFINITIONS_ORDER
                .map(ToString::to_string)
                .to_vec(),
            max_returns: 6,
            max_public_methods: 20,
            max_function_arguments: 10,
            max_file_lines: 1000,
            max_line_length: 100,
            tab_characters: 1,
        }
    }
}

impl Settings {
    pub fn is_enabled(&self, rule: Rule) -> bool {
        self.rules.contains(rule)
    }
}

#[derive(Clone, Debug)]
pub struct NamePatterns(Vec<(Rule, LazyPattern)>);

/// Small scripts only use a few of the naming rules. Compile the defaults
/// on first use, but always validate configured patterns up front.
#[derive(Clone)]
struct LazyPattern {
    default: String,
    compiled: OnceLock<NamePattern>,
}

impl LazyPattern {
    fn get(&self) -> &NamePattern {
        self.compiled
            .get_or_init(|| NamePattern::new(&self.default).expect("default patterns are valid"))
    }
}

impl fmt::Debug for LazyPattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.get().fmt(formatter)
    }
}

impl NamePatterns {
    /// Default pattern of a rule, or `None` if the rule doesn't check names.
    pub fn default_pattern(rule: Rule) -> Option<String> {
        Some(match rule {
            Rule::FunctionName => {
                format!("(_on_{PASCAL_CASE}(_[a-z0-9]+)*|{PRIVATE_SNAKE_CASE})")
            }
            Rule::ClassName | Rule::EnumName => PASCAL_CASE.to_string(),
            Rule::SubClassName => format!("_?{PASCAL_CASE}"),
            Rule::SignalName => PRIVATE_SNAKE_CASE[2..].to_string(),
            Rule::ClassVariableName
            | Rule::FunctionVariableName
            | Rule::FunctionArgumentName
            | Rule::LoopVariableName => PRIVATE_SNAKE_CASE.to_string(),
            Rule::ClassLoadVariableName | Rule::FunctionPreloadVariableName => {
                format!("({PASCAL_CASE}|{PRIVATE_SNAKE_CASE})")
            }
            Rule::EnumElementName => PRIVATE_UPPER_SNAKE_CASE[2..].to_string(),
            Rule::ConstantName => PRIVATE_UPPER_SNAKE_CASE.to_string(),
            Rule::LoadConstantName => format!("({PASCAL_CASE}|{PRIVATE_UPPER_SNAKE_CASE})"),
            _ => return None,
        })
    }

    pub fn set(&mut self, rule: Rule, pattern: NamePattern) {
        if let Some((_, current)) = self.0.iter_mut().find(|(other, _)| *other == rule) {
            current.compiled = OnceLock::from(pattern);
        }
    }

    pub(crate) fn is_match(&self, rule: Rule, name: &str) -> bool {
        self.0
            .iter()
            .find(|(other, _)| *other == rule)
            .is_none_or(|(_, pattern)| pattern.get().is_match(name))
    }
}

impl Default for NamePatterns {
    fn default() -> Self {
        Self(
            Rule::ALL
                .iter()
                .filter_map(|rule| {
                    let pattern = LazyPattern {
                        default: Self::default_pattern(*rule)?,
                        compiled: OnceLock::new(),
                    };
                    Some((*rule, pattern))
                })
                .collect(),
        )
    }
}

/// A regular expression that has to match the whole name.
#[derive(Clone)]
pub enum NamePattern {
    Simple(regex::Regex),
    /// Patterns with lookaround or backreferences, which `regex` doesn't
    /// support.
    Backtracking(Box<fancy_regex::Regex>),
}

impl NamePattern {
    pub fn new(pattern: &str) -> Result<Self, Box<fancy_regex::Error>> {
        let anchored = format!(r"\A(?:{pattern})\z");
        if let Ok(regex) = regex::Regex::new(&anchored) {
            return Ok(Self::Simple(regex));
        }
        match fancy_regex::Regex::new(&anchored) {
            Ok(regex) => Ok(Self::Backtracking(Box::new(regex))),
            Err(error) => Err(Box::new(error)),
        }
    }

    fn is_match(&self, name: &str) -> bool {
        match self {
            Self::Simple(regex) => regex.is_match(name),
            // A pattern that exceeds the backtracking limit doesn't match.
            Self::Backtracking(regex) => regex.is_match(name).unwrap_or(false),
        }
    }
}

impl fmt::Debug for NamePattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Simple(regex) => fmt::Debug::fmt(regex, formatter),
            Self::Backtracking(regex) => fmt::Debug::fmt(regex, formatter),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_whole_names() {
        let pattern = NamePattern::new("a|ab").unwrap();
        assert!(pattern.is_match("ab"));
        assert!(!pattern.is_match("abc"));
        assert!(!pattern.is_match("cab"));
    }

    #[test]
    fn patterns_support_lookahead() {
        let pattern = NamePattern::new("(?!get_)[a-z_]+").unwrap();
        assert!(pattern.is_match("name"));
        assert!(!pattern.is_match("get_name"));
    }
}
