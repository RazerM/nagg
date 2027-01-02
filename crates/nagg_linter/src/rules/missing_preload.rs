use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};
use std::str::Chars;

use ignore::Match;
use ignore::gitignore::Gitignore;
use nagg_ast::visitor::{Visitor, walk_expression, walk_module};
use nagg_ast::{Expr, ExprString, Module, StringKind};

use crate::Rule;
use crate::checker::Checker;

pub(crate) fn missing_preload(checker: &mut Checker, module: &Module) {
    if !checker.is_enabled(Rule::MissingPreload)
        || memchr::memmem::find(checker.source.as_bytes(), b"preload").is_none()
    {
        return;
    }
    let Some(script) = checker.path.and_then(|path| std::path::absolute(path).ok()) else {
        return;
    };
    let mut preloads = Preloads {
        source: checker.source,
        paths: Vec::new(),
    };
    walk_module(&mut preloads, module);
    let Some(directory) = script.parent() else {
        return;
    };
    let project = directory
        .ancestors()
        .find(|directory| directory.join("project.godot").is_file());
    for path in preloads.paths {
        let Some(content) = path_value(path, checker.source) else {
            continue;
        };
        let file = if let Some(path) = content.strip_prefix("res://") {
            let Some(project) = project else {
                continue;
            };
            resolve_path(project, path.trim_start_matches('/'))
        } else if content.contains("://") {
            continue;
        } else {
            resolve_path(directory, &content)
        };
        if !file.is_file() && !is_ignored(&file) {
            let message = if file.is_dir() {
                format!("`{content}` is a directory")
            } else {
                format!("`{content}` doesn't exist")
            };
            checker.report(Rule::MissingPreload, message, path.range);
        }
    }
}

/// Godot simplifies paths before looking for a file, even if a directory along
/// the way doesn't exist. The ignore rules also need a simplified path to strip
/// the ignore file's directory.
fn resolve_path(directory: &Path, path: &str) -> PathBuf {
    let mut file = PathBuf::new();
    for component in directory.join(path).components() {
        if component == Component::ParentDir {
            file.pop();
        } else {
            file.push(component);
        }
    }
    file
}

/// Godot treats backslashes in the string value as path separators.
fn path_value(path: ExprString, source: &str) -> Option<Cow<'_, str>> {
    let content = path.content(source);
    if !content.contains('\\') {
        return Some(Cow::Borrowed(content));
    }
    if path.kind == StringKind::Raw {
        return Some(Cow::Owned(content.replace('\\', "/")));
    }
    let mut value = String::with_capacity(content.len());
    let mut characters = content.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            value.push(character);
            continue;
        }
        let escaped = match characters.next()? {
            '\n' => continue,
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            kind @ ('u' | 'U') => unicode_escape(&mut characters, kind)?,
            other => other,
        };
        value.push(if escaped == '\\' { '/' } else { escaped });
    }
    Some(Cow::Owned(value))
}

fn unicode_escape(characters: &mut Chars<'_>, kind: char) -> Option<char> {
    fn read_code(characters: &mut Chars<'_>, kind: char) -> Option<u32> {
        let digits = if kind == 'u' { 4 } else { 6 };
        (0..digits).try_fold(0, |code, _| {
            Some(code * 16 + characters.next()?.to_digit(16)?)
        })
    }

    let first = read_code(characters, kind)?;
    if let Some(character) = char::from_u32(first) {
        return Some(character);
    }
    // Godot also accepts a pair of escaped UTF-16 surrogates.
    let ('\\', kind @ ('u' | 'U')) = (characters.next()?, characters.next()?) else {
        return None;
    };
    let second = read_code(characters, kind)?;
    char::decode_utf16([u16::try_from(first).ok()?, u16::try_from(second).ok()?])
        .next()?
        .ok()
}

struct Preloads<'a> {
    source: &'a str,
    paths: Vec<ExprString>,
}

impl<'a> Visitor<'a> for Preloads<'_> {
    fn visit_expression(&mut self, expression: &'a Expr) {
        if let Expr::Call(call) = expression
            && let Expr::Name(callee) = &call.callee
            && callee.text(self.source) == "preload"
            && let [argument] = call.arguments.arguments.as_slice()
            && let Expr::String(path) = argument.without_parentheses()
        {
            self.paths.push(*path);
        }
        walk_expression(self, expression);
    }
}

/// Ignored files may be generated or downloaded after checkout.
fn is_ignored(file: &Path) -> bool {
    for directory in file.ancestors().skip(1) {
        let gitignore: PathBuf = directory.join(".gitignore");
        if gitignore.is_file() {
            let (rules, _) = Gitignore::new(&gitignore);
            match rules.matched_path_or_any_parents(file, false) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => {}
            }
        }
        if directory.join(".git").exists() {
            break;
        }
    }
    false
}
