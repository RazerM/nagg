use std::path::Path;

#[test]
fn hooks_use_the_current_version() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md");
    let readme = std::fs::read_to_string(path).unwrap();
    let revisions: Vec<&str> = readme
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("rev: "))
        .collect();
    assert_eq!(revisions, [env!("CARGO_PKG_VERSION")]);
}
