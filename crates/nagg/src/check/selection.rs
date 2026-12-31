use std::borrow::Cow;
use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use globset::{Glob, GlobMatcher};
use nagg_linter::{RuleSelector, RuleSet, Settings};

use crate::files::relative_to_current_directory;

pub(super) struct RuleSelection {
    pub(super) select: Option<Vec<RuleSelector>>,
    pub(super) extend_select: Vec<RuleSelector>,
    pub(super) ignore: Vec<RuleSelector>,
}

impl RuleSelection {
    pub(super) fn apply(&self, rules: &mut RuleSet) {
        let mut selected = self.extend_select.clone();
        if let Some(select) = &self.select {
            *rules = RuleSet::empty();
            selected.extend(select);
        }
        rules.update(&selected, &self.ignore);
    }
}

#[derive(Default)]
pub(super) struct PerFileIgnores {
    /// Patterns are relative to this directory.
    directory: PathBuf,
    ignores: Vec<PerFileIgnore>,
}

struct PerFileIgnore {
    pattern: GlobMatcher,
    selectors: Vec<RuleSelector>,
}

impl PerFileIgnores {
    pub(super) fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_path_buf(),
            ignores: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, pattern: &str, selectors: Vec<RuleSelector>) -> Result<()> {
        let pattern = Glob::new(pattern)
            .with_context(|| format!("Invalid pattern '{pattern}' in option 'per-file-ignores'"))?
            .compile_matcher();
        self.ignores.push(PerFileIgnore { pattern, selectors });
        Ok(())
    }

    pub(super) fn settings_for<'a>(
        &self,
        script: &Path,
        current_directory: &Path,
        settings: &'a Settings,
    ) -> Cow<'a, Settings> {
        let mut settings = Cow::Borrowed(settings);
        if self.ignores.is_empty() {
            return settings;
        }
        let script = relative_to_current_directory(&current_directory.join(script));
        let script = current_directory.join(script);
        let relative = script.strip_prefix(&self.directory).ok();
        let name = script.file_name().map(Path::new);
        for ignore in &self.ignores {
            // Also match the file name so patterns without a directory match anywhere.
            if [relative, name]
                .into_iter()
                .flatten()
                .any(|path| ignore.pattern.is_match(path))
            {
                settings.to_mut().rules.update(&[], &ignore.selectors);
            }
        }
        settings
    }
}

impl fmt::Debug for PerFileIgnores {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_map()
            .entries(
                self.ignores
                    .iter()
                    .map(|ignore| (ignore.pattern.glob().glob(), &ignore.selectors)),
            )
            .finish()
    }
}
