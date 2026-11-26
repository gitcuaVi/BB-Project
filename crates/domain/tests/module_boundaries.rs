//! Tiêu chí module 01 (crates/domain/PLAN.md): domain không import adapter/network/database crate
//! và không đọc wall clock trực tiếp. Kiểm tra tĩnh trên Cargo.toml và mã nguồn `src/`.

use std::fs;
use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Dependency runtime được phép; thêm mới phải có lý do trong plan và cập nhật danh sách này.
const ALLOWED_DEPENDENCIES: &[&str] = &["serde", "unicode-normalization"];

/// API đọc đồng hồ hoặc làm I/O không được xuất hiện trong domain.
const FORBIDDEN_TOKENS: &[&str] = &[
    "SystemTime",
    "Instant::now",
    "std::time::Instant",
    "chrono",
    "std::fs",
    "std::net",
    "std::thread",
    "std::process",
    "tokio",
    "rand::",
];

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn dependency_names(manifest: &str) -> Vec<String> {
    let mut in_dependencies = false;
    let mut names = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
            continue;
        }
        if in_dependencies
            && !line.is_empty()
            && !line.starts_with('#')
            && let Some((name, _)) = line.split_once('=')
        {
            names.push(name.trim().to_owned());
        }
    }
    names
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            rust_files(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

#[test]
fn domain_depends_only_on_allowed_pure_crates() -> TestResult {
    let manifest = fs::read_to_string(manifest_dir().join("Cargo.toml"))?;
    let names = dependency_names(&manifest);
    assert!(!names.is_empty(), "parser must find [dependencies]");
    let unexpected: Vec<&String> = names
        .iter()
        .filter(|name| !ALLOWED_DEPENDENCIES.contains(&name.as_str()))
        .collect();
    assert!(
        unexpected.is_empty(),
        "domain must stay free of adapter/network/database crates: {unexpected:?}"
    );
    Ok(())
}

#[test]
fn domain_source_never_reads_clocks_or_performs_io() -> TestResult {
    let mut files = Vec::new();
    rust_files(&manifest_dir().join("src"), &mut files)?;
    assert!(!files.is_empty());
    let mut violations = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file)?;
        for token in FORBIDDEN_TOKENS {
            if source.contains(token) {
                violations.push(format!("{}: {token}", file.display()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "forbidden APIs in domain: {violations:?}"
    );
    Ok(())
}
