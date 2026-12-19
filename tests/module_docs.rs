//! Every source file under `src/` opens with a `//!` module doc (#479), so a
//! reader landing in any file learns what it owns before reading code.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|err| panic!("read {}: {err}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|err| panic!("entry in {}: {err}", dir.display()))
            .path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// A module doc is an inner doc comment, which is only legal before the first
/// item. Requiring it as the first non-blank line is therefore exact: a `//!`
/// further down belongs to a nested module or sits inside a doc example, and
/// says nothing about the file.
fn opens_with_module_doc(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .lines()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| line.starts_with("//!"))
}

#[test]
fn every_src_file_has_a_module_doc() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(
        files.len() > 100,
        "expected the full source tree under {}",
        src.display()
    );

    let mut missing: Vec<String> = files
        .iter()
        .filter(|path| {
            let text = fs::read_to_string(path)
                .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
            !opens_with_module_doc(&text)
        })
        .map(|path| {
            path.strip_prefix(&src)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    missing.sort();
    assert!(
        missing.is_empty(),
        "src files that do not start with a `//!` module doc:\n  {}",
        missing.join("\n  ")
    );
}

#[test]
fn module_doc_must_be_the_first_non_blank_line() {
    assert!(opens_with_module_doc(
        "//! Owns the frame loop.\nuse super::*;\n"
    ));
    assert!(opens_with_module_doc("\n\n//! Owns the frame loop.\n"));
    assert!(opens_with_module_doc("\u{feff}//! Owns the frame loop.\n"));

    assert!(!opens_with_module_doc(""));
    assert!(!opens_with_module_doc("use super::*;\n"));
    // A doc on a nested module, or one quoted in an example, does not count.
    assert!(!opens_with_module_doc(
        "use super::*;\n\nmod inner {\n    //! Inner module doc.\n}\n"
    ));
    assert!(!opens_with_module_doc(
        "/// ```\n/// //! crate doc in an example\n/// ```\nfn f() {}\n"
    ));
    assert!(!opens_with_module_doc("// plain comment\n//! late doc\n"));
}
