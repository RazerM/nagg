use std::collections::HashSet;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

/// Finds `.gd` files. Directories are searched recursively, in alphabetical
/// order. Files are used as they are, unless they are in an excluded
/// directory.
pub(crate) fn find_scripts(
    paths: &[PathBuf],
    excluded_directories: &HashSet<String>,
) -> Vec<PathBuf> {
    let mut scripts = Vec::new();
    for path in paths {
        if path.is_dir() {
            find_scripts_in_directory(path, excluded_directories, &mut scripts);
        } else if !is_in_excluded_directory(path, excluded_directories) {
            scripts.push(path.clone());
        }
    }
    scripts
}

fn find_scripts_in_directory(
    directory: &Path,
    excluded_directories: &HashSet<String>,
    scripts: &mut Vec<PathBuf>,
) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries
        .filter_map(Result::ok)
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
            scripts.push(entry.path());
        }
    }
    for directory in directories {
        find_scripts_in_directory(&directory, excluded_directories, scripts);
    }
}

fn is_in_excluded_directory(path: &Path, excluded_directories: &HashSet<String>) -> bool {
    // The directories above the current one don't count.
    let path = relative_to_current_directory(path);
    let mut directories = Vec::new();
    for component in path.parent().into_iter().flat_map(Path::components) {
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
    let Ok(current_directory) = std::env::current_dir() else {
        return normalized;
    };
    match normalized.strip_prefix(current_directory) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => normalized,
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
