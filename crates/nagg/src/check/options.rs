use anyhow::{Context, Result, bail};
use nagg_linter::settings::{NamePattern, NamePatterns};
use nagg_linter::{Rule, Settings};

use crate::config::{ConfigFile, NaggConfig};

/// Options besides `disable` and the ones for names.
const OPTIONS: [&str; 7] = [
    "class-definitions-order",
    "function-arguments-number",
    "max-file-lines",
    "max-line-length",
    "max-public-methods",
    "max-returns",
    "tab-characters",
];

/// Overrides the default settings with the options in `nagg.toml`. They have
/// the same names as in `gdlintrc`.
pub(super) fn apply_nagg_config(config: &NaggConfig, settings: &mut Settings) -> Result<()> {
    let mut names = vec!["disable"];
    names.extend(OPTIONS);
    names.extend(
        Rule::ALL
            .iter()
            .filter(|rule| NamePatterns::default_pattern(**rule).is_some())
            .map(|rule| rule.name()),
    );
    config.check.expect_options(&names)?;
    for name in config.check.strings("disable")?.unwrap_or_default() {
        if Rule::from_name(&name).is_none() {
            bail!("Unknown rule '{name}' in option 'disable'");
        }
    }
    if let Some(line_length) = config.line_length()? {
        settings.max_line_length = line_length;
    }
    apply(&config.check, settings)
}

/// Applies options from `config`, ignoring unknown keys so a `gdlintrc` from
/// another gdtoolkit version still works.
pub(super) fn apply(config: &ConfigFile, settings: &mut Settings) -> Result<()> {
    for name in config.strings("disable")?.unwrap_or_default() {
        if let Some(rule) = Rule::from_name(&name) {
            settings.rules.remove(rule);
        }
    }
    for rule in Rule::ALL {
        if NamePatterns::default_pattern(*rule).is_none() {
            continue;
        }
        if let Some(pattern) = config.string(rule.name())? {
            let pattern = NamePattern::new(pattern)
                .with_context(|| format!("Option '{}' has an invalid pattern", rule.name()))?;
            settings.name_patterns.set(*rule, pattern);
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
