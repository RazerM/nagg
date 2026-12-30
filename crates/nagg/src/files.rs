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
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    let mut directories = Vec::new();
    for entry in entries {
        let name = entry.file_name();
        // Links to directories aren't followed, because they can be circular.
        if entry.file_type().is_ok_and(|file_type| file_type.is_dir()) {
            if !name
                .to_str()
                .is_some_and(|name| excluded_directories.contains(name))
            {
                directories.push(entry.path());
            }
        } else if name.as_encoded_bytes().ends_with(b".gd") && !entry.path().is_dir() {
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
    path.parent().is_some_and(|directory| {
        directory.components().any(|component| {
            matches!(component, Component::Normal(name)
                if name.to_str().is_some_and(|name| excluded_directories.contains(name)))
        })
    })
}

/// Removes `.` and `..` where possible and makes paths inside the current
/// directory relative to it.
pub(crate) fn relative_to_current_directory(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) =>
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
