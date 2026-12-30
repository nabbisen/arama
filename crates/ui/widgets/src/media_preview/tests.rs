//! T110 handoff §6.7: `image(PathBuf)` and `image(path` go through a
//! `From` impl `clippy.toml`'s `disallowed-methods` cannot name - this
//! scans the workspace's own non-test `.rs` sources for both patterns
//! textually, since a lint cannot.

use std::path::{Path, PathBuf};

/// Directories under the workspace root this scans: every workspace
/// member's own `src/` (handoff §4's change scope is these same
/// crates, but the scan itself is workspace-wide - the rule holds
/// everywhere, not only where this task happened to touch).
const SCAN_ROOTS: &[&str] = &["app/src", "crates", "env/src"];

/// Paths to skip: generated build output, and this project's own
/// gitignored scratch area (handoff: "no fixture image files
/// committed" - `.git-exclude` can hold anything, including another
/// in-flight worktree's own copy of this very source tree).
const SKIP_DIR_NAMES: &[&str] = &["target", ".git-exclude", ".git"];

fn workspace_root() -> PathBuf {
    // `crates/ui/widgets` -> workspace root.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("CARGO_MANIFEST_DIR is three levels under the workspace root")
        .to_path_buf()
}

/// Whether `path` is a test file by this project's own convention
/// (handoff §7: "All in `tests.rs` or `tests/` files; no inline
/// `#[test]` modules") - so this scan, like clippy's own
/// `disallowed-methods`, only ever fires on production code.
fn is_test_file(path: &Path) -> bool {
    if path.file_name().is_some_and(|name| name == "tests.rs") {
        return true;
    }
    path.components().any(|c| c.as_os_str() == "tests")
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|name| SKIP_DIR_NAMES.iter().any(|skip| name == *skip))
            {
                continue;
            }
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Every match of `image(PathBuf` or `image(path` (case-sensitive,
/// the exact two patterns handoff §6.7 names) found outside a test
/// file, as `(file, line number, line text)`.
fn scan() -> Vec<(PathBuf, usize, String)> {
    let root = workspace_root();
    let mut files = Vec::new();
    for relative in SCAN_ROOTS {
        collect_rs_files(&root.join(relative), &mut files);
    }

    let mut hits = Vec::new();
    for file in files {
        if is_test_file(&file) {
            continue;
        }
        let Ok(contents) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (index, line) in contents.lines().enumerate() {
            if line.contains("image(PathBuf") || line.contains("image(path") {
                hits.push((file.clone(), index + 1, line.trim().to_owned()));
            }
        }
    }
    hits
}

#[test]
fn no_non_test_source_builds_an_image_handle_from_a_bare_path() {
    let hits = scan();
    assert!(
        hits.is_empty(),
        "found `image(PathBuf` or `image(path` outside a test file - every one of the \
         four sites (handoff §2) must go through `media_preview::view` instead:\n{}",
        hits.iter()
            .map(|(file, line, text)| format!("  {}:{line}: {text}", file.display()))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Proves the scan itself actually looks at real files and would catch
/// a real hit - run once by hand with a scratch line added to a real,
/// non-test source file under one of `SCAN_ROOTS`, confirmed to fail,
/// then the scratch line was removed (handoff §6.7: "show the lint
/// firing on a scratch line, then remove it" - the same discipline
/// applied to this textual scan, which no lint can run for). This test
/// instead proves the scan's own *mechanics* on a synthetic temp tree,
/// so the proof stays in the repository rather than only in a review
/// transcript.
#[test]
fn the_scan_mechanism_itself_finds_a_planted_hit_in_a_non_test_file_and_ignores_one_in_a_test_file()
{
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/real.rs"),
        "fn f() { let _ = image(PathBuf::from(\"x\")); }\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("src/tests.rs"),
        "fn f() { let _ = image(path.clone()); }\n",
    )
    .unwrap();

    let mut files = Vec::new();
    collect_rs_files(dir.path(), &mut files);
    let hits: Vec<_> = files
        .into_iter()
        .filter(|f| !is_test_file(f))
        .flat_map(|file| {
            let contents = std::fs::read_to_string(&file).unwrap();
            contents
                .lines()
                .enumerate()
                .filter(|(_, line)| line.contains("image(PathBuf") || line.contains("image(path"))
                .map(|(i, line)| (file.clone(), i + 1, line.to_owned()))
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(
        hits.len(),
        1,
        "must find exactly the one hit in the non-test file: {hits:?}"
    );
    assert!(hits[0].0.ends_with("real.rs"));
}
