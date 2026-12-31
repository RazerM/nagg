//! Finds and reads `nagg.toml`, and the `gdlintrc` and `gdformatrc` files of
//! gdtoolkit.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use saphyr::{LoadableYamlNode, MarkedYaml, YamlData};

pub(crate) const FILE_NAME: &str = "nagg.toml";

pub(crate) enum ConfigSource {
    Nagg(PathBuf),
    /// `gdlintrc` or `gdformatrc`.
    Gdtoolkit(PathBuf),
}

impl ConfigSource {
    /// Looks for a config in `directory` and the directories above it, except
    /// for the root directory. `nagg.toml` takes precedence over a gdtoolkit
    /// config in any of them.
    pub(crate) fn find(directory: &Path, gdtoolkit_name: &str) -> Option<Self> {
        find_file(directory, &[FILE_NAME])
            .map(Self::Nagg)
            .or_else(|| {
                let hidden_name = format!(".{gdtoolkit_name}");
                find_file(directory, &[gdtoolkit_name, &hidden_name]).map(Self::Gdtoolkit)
            })
    }

    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Nagg(path) | Self::Gdtoolkit(path) => path,
        }
    }
}

fn find_file(directory: &Path, names: &[&str]) -> Option<PathBuf> {
    directory
        .ancestors()
        .filter(|ancestor| ancestor.parent().is_some())
        .flat_map(|ancestor| names.iter().map(|name| ancestor.join(name)))
        .find(|path| path.is_file())
}

pub(crate) struct NaggConfig {
    general: ConfigFile,
    pub(crate) check: ConfigFile,
    pub(crate) format: ConfigFile,
}

impl NaggConfig {
    pub(crate) fn read(path: &Path) -> Result<Self> {
        let text = read_config(path)?;
        Self::parse(&text).with_context(|| format!("Invalid config file '{}'", path.display()))
    }

    fn parse(text: &str) -> Result<Self> {
        let mut table: toml::Table = text.parse()?;
        let mut section = |name: &str| match table.remove(name) {
            None => Ok(ConfigFile::default()),
            Some(toml::Value::Table(table)) => Ok(ConfigFile::from_toml(table)),
            Some(_) => bail!("'{name}' has to be a section"),
        };
        let check = section("check")?;
        let format = section("format")?;
        let general = ConfigFile::from_toml(table);
        general.expect_options(&["exclude", "line-length"])?;
        Ok(Self {
            general,
            check,
            format,
        })
    }

    pub(crate) fn line_length(&self) -> Result<Option<usize>> {
        self.general.number("line-length")
    }

    /// Directories to skip in addition to the default.
    pub(crate) fn excluded_directories(&self) -> Result<HashSet<String>> {
        let mut directories = default_excluded_directories();
        for directory in self.general.strings("exclude")?.unwrap_or_default() {
            if directory.contains(['/', '\\', '*']) {
                bail!(
                    "Option 'exclude' has to be a list of directory names, not paths or patterns"
                );
            }
            directories.insert(directory);
        }
        Ok(directories)
    }
}

fn read_config(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .with_context(|| format!("Cannot read config file '{}'", path.display()))
}

/// The options in a gdtoolkit config, which is a YAML mapping, or in a section
/// of `nagg.toml`.
#[derive(Default)]
pub(crate) struct ConfigFile {
    entries: Vec<(String, Value)>,
}

enum Value {
    Null,
    Boolean(bool),
    Integer(i64),
    String(String),
    /// A sequence, or the keys of a mapping. gdtoolkit writes
    /// `excluded_directories` as a YAML set, which is a mapping.
    List(Vec<Value>),
    Section(ConfigFile),
    Other,
}

impl Value {
    fn from_yaml(value: &MarkedYaml) -> Self {
        match &value.data {
            YamlData::Tagged(_, value) => Self::from_yaml(value),
            YamlData::Sequence(values) => Self::List(values.iter().map(Self::from_yaml).collect()),
            YamlData::Mapping(mapping) => Self::List(mapping.keys().map(Self::from_yaml).collect()),
            value => {
                if value.is_null() {
                    Self::Null
                } else if let Some(boolean) = value.as_bool() {
                    Self::Boolean(boolean)
                } else if let Some(integer) = value.as_integer() {
                    Self::Integer(integer)
                } else if let Some(string) = value.as_str() {
                    Self::String(string.to_string())
                } else {
                    Self::Other
                }
            }
        }
    }
}

impl From<toml::Value> for Value {
    fn from(value: toml::Value) -> Self {
        match value {
            toml::Value::Boolean(boolean) => Self::Boolean(boolean),
            toml::Value::Integer(integer) => Self::Integer(integer),
            toml::Value::String(string) => Self::String(string),
            toml::Value::Array(values) => Self::List(values.into_iter().map(Self::from).collect()),
            toml::Value::Table(table) => Self::Section(ConfigFile::from_toml(table)),
            _ => Self::Other,
        }
    }
}

impl ConfigFile {
    fn from_toml(table: toml::Table) -> Self {
        Self {
            entries: table
                .into_iter()
                .map(|(key, value)| (key, Value::from(value)))
                .collect(),
        }
    }

    pub(crate) fn expect_options(&self, names: &[&str]) -> Result<()> {
        for key in self.options() {
            if !names.contains(&key) {
                bail!("Unknown option '{key}'");
            }
        }
        Ok(())
    }

    pub(crate) fn options(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(key, _)| key.as_str())
    }

    pub(crate) fn read(path: &Path) -> Result<Self> {
        let text = read_config(path)?;
        Self::parse(&text).with_context(|| format!("Invalid config file '{}'", path.display()))
    }

    fn parse(text: &str) -> Result<Self> {
        let documents = MarkedYaml::load_from_str(text)?;
        let entries = match documents.first().map(|document| &document.data) {
            Some(YamlData::Mapping(mapping)) => mapping
                .iter()
                .filter_map(|(key, node)| {
                    let mut value = Value::from_yaml(node);
                    let first_character = text.chars().nth(node.span.start.index());
                    let is_quoted = matches!(first_character, Some('"' | '\''));
                    // gdtoolkit reads these like `true` and `false`.
                    if let Value::String(string) = &value
                        && !is_quoted
                    {
                        match string.to_ascii_lowercase().as_str() {
                            "yes" | "on" => value = Value::Boolean(true),
                            "no" | "off" => value = Value::Boolean(false),
                            _ => {}
                        }
                    }
                    Some((key.data.as_str()?.to_string(), value))
                })
                .collect(),
            Some(document) if !document.is_null() => bail!("Expected a mapping of options"),
            _ => Vec::new(),
        };
        Ok(Self { entries })
    }

    /// The value of an option. `null` counts as missing.
    fn get(&self, option: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(key, value)| key == option && !matches!(value, Value::Null))
            .map(|(_, value)| value)
    }

    pub(crate) fn string(&self, option: &str) -> Result<Option<&str>> {
        match self.get(option) {
            None => Ok(None),
            Some(Value::String(string)) => Ok(Some(string)),
            Some(_) => bail!("Option '{option}' has to be a string"),
        }
    }

    pub(crate) fn boolean(&self, option: &str) -> Result<Option<bool>> {
        match self.get(option) {
            None => Ok(None),
            Some(Value::Boolean(boolean)) => Ok(Some(*boolean)),
            Some(_) => bail!("Option '{option}' has to be true or false"),
        }
    }

    pub(crate) fn number(&self, option: &str) -> Result<Option<usize>> {
        let number = match self.get(option) {
            None => return Ok(None),
            Some(Value::Integer(integer)) => usize::try_from(*integer).ok(),
            Some(_) => None,
        };
        match number {
            Some(number) => Ok(Some(number)),
            None => bail!("Option '{option}' has to be a whole number"),
        }
    }

    pub(crate) fn strings(&self, option: &str) -> Result<Option<Vec<String>>> {
        let values = match self.get(option) {
            None => return Ok(None),
            Some(Value::List(values)) => values,
            Some(_) => bail!("Option '{option}' has to be a list"),
        };
        values
            .iter()
            .map(|value| match value {
                Value::String(string) => Ok(string.clone()),
                _ => bail!("Option '{option}' has to be a list of strings"),
            })
            .collect::<Result<Vec<String>>>()
            .map(Some)
    }

    pub(crate) fn section(&self, option: &str) -> Result<Option<&ConfigFile>> {
        match self.get(option) {
            None => Ok(None),
            Some(Value::Section(section)) => Ok(Some(section)),
            Some(_) => bail!("Option '{option}' has to be a section"),
        }
    }

    /// Replaces the default excluded directories if set.
    pub(crate) fn excluded_directories(&self) -> Result<HashSet<String>> {
        Ok(match self.strings("excluded_directories")? {
            Some(directories) => directories.into_iter().collect(),
            None => default_excluded_directories(),
        })
    }
}

pub(crate) fn default_excluded_directories() -> HashSet<String> {
    HashSet::from([".git".to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_are_lists() {
        let config =
            ConfigFile::parse("excluded_directories: !!set\n  .git: null\n  addons: null\n")
                .unwrap();
        assert_eq!(
            config.strings("excluded_directories").unwrap(),
            Some(vec![".git".to_string(), "addons".to_string()])
        );
    }

    #[test]
    fn nagg_config_has_sections() {
        let config = NaggConfig::parse(
            "line-length = 80\nexclude = [\"addons\"]\n[check]\nmax-returns = 3\n",
        )
        .unwrap();
        assert_eq!(config.line_length().unwrap(), Some(80));
        assert_eq!(
            config.excluded_directories().unwrap(),
            HashSet::from([".git".to_string(), "addons".to_string()])
        );
        assert_eq!(config.check.number("max-returns").unwrap(), Some(3));
        assert_eq!(config.format.number("indent-width").unwrap(), None);
    }

    #[test]
    fn unknown_nagg_options_are_errors() {
        let error = NaggConfig::parse("line_length = 80\n").err().unwrap();
        assert_eq!(error.to_string(), "Unknown option 'line_length'");
        let error = NaggConfig::parse("check = true\n").err().unwrap();
        assert_eq!(error.to_string(), "'check' has to be a section");
    }

    #[test]
    fn empty_files_use_defaults() {
        let config = ConfigFile::parse("# Nothing here\n").unwrap();
        assert_eq!(config.number("line_length").unwrap(), None);
    }

    #[test]
    fn yes_and_no_are_booleans() {
        let config = ConfigFile::parse(
            "use_tabs: yes\nsafety_checks: Off\nexcluded_directories: ['on']\nclass-name: 'on'\n",
        )
        .unwrap();
        assert_eq!(config.boolean("use_tabs").unwrap(), Some(true));
        assert_eq!(config.boolean("safety_checks").unwrap(), Some(false));
        assert_eq!(
            config.strings("excluded_directories").unwrap(),
            Some(vec!["on".to_string()])
        );
        assert_eq!(config.string("class-name").unwrap(), Some("on"));
    }

    #[test]
    fn wrong_types_are_errors() {
        let config = ConfigFile::parse("line_length: wide\n").unwrap();
        assert_eq!(
            config.number("line_length").unwrap_err().to_string(),
            "Option 'line_length' has to be a whole number"
        );
    }
}
