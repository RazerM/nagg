use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use nagg_linter::settings::{NamePattern, NamePatterns};
use nagg_linter::{Rule, RuleSelector, Settings};

use super::selection::{PerFileIgnores, RuleSelection};
use crate::config::{ConfigFile, NaggConfig};

/// Check options other than rule selection and name patterns.
const OPTIONS: [&str; 7] = [
    "class-definitions-order",
    "function-arguments-number",
    "max-file-lines",
    "max-line-length",
    "max-public-methods",
    "max-returns",
    "tab-characters",
];

/// Rules gdtoolkit turns on that are off by default in Nagg.
const GDTOOLKIT_RULES: [Rule; 11] = [
    Rule::MaxLineLength,
    Rule::MixedTabsAndSpaces,
    Rule::TrailingWhitespace,
    Rule::ClassDefinitionsOrder,
    Rule::DuplicatedLoad,
    Rule::NoElifReturn,
    Rule::NoElseReturn,
    Rule::FunctionArgumentsNumber,
    Rule::MaxFileLines,
    Rule::MaxPublicMethods,
    Rule::MaxReturns,
];

/// Applies linter options from `nagg.toml`. `directory` is the directory
/// containing the config file, used as the base for `per-file-ignores`.
pub(super) fn apply_nagg_config(
    config: &NaggConfig,
    directory: &Path,
    settings: &mut Settings,
) -> Result<PerFileIgnores> {
    if config.check.options().any(|option| option == "disable") {
        bail!("Unknown option 'disable'; use 'ignore' instead");
    }
    let mut names = vec!["select", "extend-select", "ignore", "per-file-ignores"];
    names.extend(OPTIONS);
    names.extend(
        Rule::ALL
            .iter()
            .filter(|rule| NamePatterns::default_pattern(**rule).is_some())
            .map(|rule| rule.name()),
    );
    config.check.expect_options(&names)?;
    let selection = RuleSelection {
        select: selectors(&config.check, "select")?,
        extend_select: selectors(&config.check, "extend-select")?.unwrap_or_default(),
        ignore: selectors(&config.check, "ignore")?.unwrap_or_default(),
    };
    selection.apply(&mut settings.rules);
    let mut per_file_ignores = PerFileIgnores::new(directory);
    if let Some(section) = config.check.section("per-file-ignores")? {
        for pattern in section.options() {
            let ignored = selectors(section, pattern)?.unwrap_or_default();
            per_file_ignores.add(pattern, ignored)?;
        }
    }
    if let Some(line_length) = config.line_length()? {
        settings.max_line_length = line_length;
    }
    apply(&config.check, settings)?;
    Ok(per_file_ignores)
}

fn selectors(config: &ConfigFile, option: &str) -> Result<Option<Vec<RuleSelector>>> {
    let Some(names) = config.strings(option)? else {
        return Ok(None);
    };
    names
        .iter()
        .map(|name| {
            RuleSelector::from_name(name)
                .with_context(|| format!("Unknown rule or category '{name}' in '{option}'"))
        })
        .collect::<Result<Vec<RuleSelector>>>()
        .map(Some)
}

/// Applies options from a `gdlintrc`. The default rules and gdtoolkit's rules
/// are on unless listed in `disable`. Unknown options and rules are ignored so
/// a config from another gdtoolkit version still works.
pub(super) fn apply_gdlintrc(config: &ConfigFile, settings: &mut Settings) -> Result<()> {
    for rule in GDTOOLKIT_RULES {
        settings.rules.insert(rule);
    }
    for name in config.strings("disable")?.unwrap_or_default() {
        if let Some(rule) = Rule::from_name(&name) {
            settings.rules.remove(rule);
        }
    }
    apply(config, settings)
}

/// Applies rule options shared by `nagg.toml` and `gdlintrc`.
fn apply(config: &ConfigFile, settings: &mut Settings) -> Result<()> {
    for rule in Rule::ALL {
        if NamePatterns::default_pattern(*rule).is_none() {
            continue;
        }
        if let Some(pattern) = config.string(rule.name())? {
            let pattern = NamePattern::new(pattern)
                .with_context(|| format!("Option '{}' has an invalid pattern", rule.name()))?;
            Arc::make_mut(&mut settings.name_patterns).set(*rule, pattern);
        }
    }
    if let Some(order) = config.strings("class-definitions-order")? {
        settings.class_definitions_order = order;
    }
    for (option, setting) in [
        ("max-returns", &mut settings.max_returns),
        ("max-public-methods", &mut settings.max_public_methods),
        (
            "function-arguments-number",
            &mut settings.max_function_arguments,
        ),
        ("max-file-lines", &mut settings.max_file_lines),
        ("max-line-length", &mut settings.max_line_length),
        ("tab-characters", &mut settings.tab_characters),
    ] {
        if let Some(number) = config.number(option)? {
            *setting = number;
        }
    }
    Ok(())
}
