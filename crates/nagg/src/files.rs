use std::collections::HashSet;
use std::fs::DirEntry;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

struct Script {
    path: PathBuf,
    /// Where the script is if its path can lead to the same script as another.
    target: Option<PathBuf>,
}

/// Finds `.gd` files. Directories are searched recursively, in alphabetical
/// order. Paths in an excluded directory are skipped.
///
/// The result includes directories that can't be read, so that reading them as
/// a script reports the reason.
pub(crate) fn find_scripts(
    paths: &[PathBuf],
    excluded_directories: &HashSet<String>,
) -> Vec<PathBuf> {
    let mut scripts = Vec::new();
    for path in paths {
        if path.is_dir() {
            if !is_excluded(path, excluded_directories) {
                let first = scripts.len();
                find_scripts_in_directory(path, excluded_directories, &mut scripts);
                if let Some(target) = target(path) {
                    for script in &mut scripts[first..] {
                        if script.target.is_none()
                            && let Ok(rest) = script.path.strip_prefix(path)
                        {
                            script.target = Some(target.join(rest));
                        }
                    }
                }
            }
        } else if !is_in_excluded_directory(path, excluded_directories) {
            scripts.push(Script {
                path: path.clone(),
                target: target(path),
            });
        }
    }
    if paths.len() > 1 || scripts.iter().any(|script| script.target.is_some()) {
        let mut seen = HashSet::new();
        scripts.retain_mut(|script| {
            let target = script.target.take();
            seen.insert(target.unwrap_or_else(|| relative_to_current_directory(&script.path)))
        });
    }
    scripts.into_iter().map(|script| script.path).collect()
}

/// The path of a script without links, relative to the current directory if the
/// script is in it.
pub(crate) fn link_target(path: &Path) -> PathBuf {
    target(path).unwrap_or_else(|| relative_to_current_directory(path))
}

/// Where a path leads if that isn't clear from the path itself.
fn target(path: &Path) -> Option<PathBuf> {
    static CURRENT_DIRECTORY: LazyLock<Option<PathBuf>> =
        LazyLock::new(|| std::env::current_dir().ok()?.canonicalize().ok());

    let path = relative_to_current_directory(path);
    let is_outside = path.is_absolute() || path.starts_with("..");
    // Links above the current directory don't count.
    if !is_outside && !path.ancestors().any(Path::is_symlink) {
        return None;
    }
    let target = path.canonicalize().ok()?;
    let relative = CURRENT_DIRECTORY
        .as_ref()
        .and_then(|directory| target.strip_prefix(directory).ok());
    Some(relative.map_or_else(|| target.clone(), Path::to_path_buf))
}

fn find_scripts_in_directory(
    directory: &Path,
    excluded_directories: &HashSet<String>,
    scripts: &mut Vec<Script>,
) {
    let Ok(entries) = std::fs::read_dir(directory).and_then(Iterator::collect::<io::Result<_>>)
    else {
        scripts.push(Script {
            path: directory.to_path_buf(),
            target: None,
        });
        return;
    };
    let entries: Vec<DirEntry> = entries;
    let mut entries: Vec<_> = entries
        .into_iter()
        .map(|entry| (entry.file_name(), entry))
        .collect();
    entries.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    let mut directories = Vec::new();
    for (name, entry) in entries {
        let file_type = entry.file_type().ok();
        // Links to directories aren't followed, because they can be circular.
        if file_type.is_some_and(|kind| kind.is_dir()) {
            if !name
                .to_str()
                .is_some_and(|name| excluded_directories.contains(name))
            {
                directories.push(entry.path());
            }
        } else if name.as_encoded_bytes().ends_with(b".gd")
            && (file_type.is_some_and(|kind| kind.is_file()) || !entry.path().is_dir())
        {
            let path = entry.path();
            let is_link = file_type.is_some_and(|kind| kind.is_symlink());
            scripts.push(Script {
                target: is_link.then(|| link_target(&path)),
                path,
            });
        }
    }
    for directory in directories {
        find_scripts_in_directory(&directory, excluded_directories, scripts);
    }
}

fn is_in_excluded_directory(path: &Path, excluded_directories: &HashSet<String>) -> bool {
    // The directories above the current one don't count.
    let path = relative_to_current_directory(path);
    path.parent()
        .is_some_and(|directory| is_excluded(directory, excluded_directories))
}

/// Whether a directory or one that it is in is excluded.
fn is_excluded(directory: &Path, excluded_directories: &HashSet<String>) -> bool {
    let directory = relative_to_current_directory(directory);
    let mut directories = Vec::new();
    for component in directory.components() {
        match component {
            Component::Normal(name) => directories.push(name),
            // The script isn't in a directory that its path leaves again.
            Component::ParentDir => {
                directories.pop();
            }
            _ => {}
        }
    }
    directories.into_iter().any(|name| {
        name.to_str()
            .is_some_and(|name| excluded_directories.contains(name))
    })
}

/// Removes `.` and `..` where possible and makes paths inside the current
/// directory relative to it. A `..` after a link stays, because it leads to the
/// parent of the link's target. It also stays after a missing directory, to show
/// why the path is wrong.
pub(crate) fn relative_to_current_directory(path: &Path) -> PathBuf {
    static CURRENT_DIRECTORY: LazyLock<Option<PathBuf>> =
        LazyLock::new(|| std::env::current_dir().ok());

    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) && normalized.is_dir()
                    && !normalized.is_symlink() =>
            {
                normalized.pop();
            }
            _ => normalized.push(component),
        }
    }
    let relative = CURRENT_DIRECTORY
        .as_ref()
        .and_then(|directory| normalized.strip_prefix(directory).ok());
    match relative {
        Some(relative) => relative.to_path_buf(),
        None => normalized,
    }
}

/// The relative path for other programs, which expect `/` on Windows too.
pub(crate) fn portable_path(path: &Path) -> String {
    relative_to_current_directory(path)
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

pub(crate) fn write_atomically(path: &Path, contents: &[u8]) -> io::Result<()> {
    // The target of a link is replaced, not the link.
    let path = path.canonicalize()?;
    // Read-only files could be replaced as well, but shouldn't.
    std::fs::OpenOptions::new().write(true).open(&path)?;
    let directory = path.parent().unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(contents)?;
    file.as_file()
        .set_permissions(std::fs::metadata(&path)?.permissions())?;
    file.persist(&path)?;
    Ok(())
}

/// The reason for an I/O error, without the error code that Rust adds.
pub(crate) fn describe_io_error(error: &io::Error) -> String {
    let description = error.to_string();
    match description.find(" (os error") {
        Some(index) => description[..index].to_string(),
        None => description,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn parents_of_links_and_missing_directories_are_kept() {
        let directory = TempDir::new().unwrap();
        fs::create_dir(directory.path().join("target")).unwrap();
        symlink("target", directory.path().join("link")).unwrap();
        let normalize = |path: &str| relative_to_current_directory(&directory.path().join(path));

        assert_eq!(
            normalize("target/.././script.gd"),
            directory.path().join("script.gd")
        );
        assert_eq!(
            normalize("link/../script.gd"),
            directory.path().join("link/../script.gd")
        );
        assert_eq!(
            normalize("missing/../script.gd"),
            directory.path().join("missing/../script.gd")
        );
    }

    #[test]
    fn directories_that_a_path_leaves_are_not_excluded() {
        let directory = TempDir::new().unwrap();
        fs::create_dir(directory.path().join("target")).unwrap();
        symlink("target", directory.path().join("link")).unwrap();
        let excluded_directories = HashSet::from(["link".to_string()]);
        let is_excluded = |path: &str| {
            is_in_excluded_directory(&directory.path().join(path), &excluded_directories)
        };

        assert!(is_excluded("link/script.gd"));
        assert!(!is_excluded("link/../script.gd"));
    }
}
