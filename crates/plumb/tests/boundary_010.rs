//! 010 T003 (spec FR-036, research R1): the semantic candidates of `plumb-related` stay outside
//! the deterministic core and its results.
//!
//! - `plumb-related` depends on `plumb-core`, and `plumb-core` does not depend on
//!   `plumb-related` (Cargo forbids the cycle, so no core result can call it);
//! - below `crates/plumb/src/commands/`, only `related.rs` and `sections.rs` name
//!   `plumb_related`;
//! - below `crates/plumb/src/mcp/`, `plumb_related` is named only inside the dispatch of the
//!   `related` and `sections` tools: a function whose name contains `related` or `sections`;
//! - the hooks (`crates/plumb/src/hook/`) never name it (the FR-027 pointer line is static text,
//!   research R11).
//!
//! Before US3 exists nothing names `plumb_related`, so the source checks pass trivially; they
//! keep their meaning once `related` and `sections` are built.

use std::path::{Path, PathBuf};

const NAME: &str = "plumb_related";

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The `[dependencies]`-like tables of a Cargo manifest that name `dep`, as `(table, line)`.
fn dependency_lines(manifest: &str, dep: &str) -> Vec<(String, String)> {
    let mut table = String::new();
    let mut out = Vec::new();
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            table = t.to_string();
            continue;
        }
        if t.starts_with('#') {
            continue;
        }
        let key = t.split(['=', '.', ' ']).next().unwrap_or_default();
        if table.contains("dependencies") && key == dep {
            out.push((table.clone(), t.to_string()));
        }
    }
    out
}

/// Every `.rs` file below `dir`, sorted, relative to `dir` with `/`.
fn rust_files(dir: &Path) -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

/// The name of the innermost `fn` whose definition starts before line `n` (0-based) of `text`:
/// the last line before it that declares a function.
fn enclosing_fn(text: &str, n: usize) -> Option<String> {
    let lines: Vec<&str> = text.lines().take(n + 1).collect();
    lines.into_iter().rev().find_map(|l| {
        let t = l.trim_start();
        let rest: &str = ["pub(crate) fn ", "pub fn ", "fn "]
            .into_iter()
            .find_map(|p| t.strip_prefix(p))?;
        Some(
            rest.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap_or_default()
                .to_string(),
        )
    })
}

#[test]
fn plumb_core_does_not_depend_on_plumb_related() {
    let core = std::fs::read_to_string(crates().join("plumb-core/Cargo.toml")).unwrap();
    assert_eq!(dependency_lines(&core, "plumb-related"), Vec::new());
    for (rel, text) in rust_files(&crates().join("plumb-core/src")) {
        assert!(!text.contains(NAME), "plumb-core/src/{rel} names {NAME}");
    }
}

#[test]
fn plumb_related_depends_on_plumb_core() {
    let related = std::fs::read_to_string(crates().join("plumb-related/Cargo.toml")).unwrap();
    let deps = dependency_lines(&related, "plumb-core");
    assert!(
        deps.iter().any(|(t, _)| t == "[dependencies]"),
        "plumb-related must build on plumb-core: {deps:?}"
    );
    // The fixture generator never uses the advisory crate either.
    let fixtures = std::fs::read_to_string(crates().join("plumb-fixtures/Cargo.toml")).unwrap();
    assert_eq!(dependency_lines(&fixtures, "plumb-related"), Vec::new());
}

#[test]
fn commands_name_plumb_related_only_in_related_and_sections() {
    let dir = crates().join("plumb/src/commands");
    for (rel, text) in rust_files(&dir) {
        if rel == "related.rs" || rel == "sections.rs" {
            continue;
        }
        assert!(
            !text.contains(NAME),
            "commands/{rel} names {NAME}; only related.rs and sections.rs may"
        );
    }
}

#[test]
fn mcp_names_plumb_related_only_in_the_related_and_sections_dispatch() {
    let dir = crates().join("plumb/src/mcp");
    for (rel, text) in rust_files(&dir) {
        for (n, line) in text.lines().enumerate() {
            if !line.contains(NAME) {
                continue;
            }
            let f = enclosing_fn(&text, n);
            assert!(
                f.as_deref()
                    .is_some_and(|f| f.contains("related") || f.contains("sections")),
                "mcp/{rel}:{}: {NAME} outside the related/sections dispatch (in fn {f:?})",
                n + 1
            );
        }
    }
}

#[test]
fn hooks_never_name_plumb_related() {
    for sub in ["hook", "commands/hook.rs"] {
        let p = crates().join("plumb/src").join(sub);
        let files = if p.is_dir() {
            rust_files(&p)
        } else {
            vec![(sub.to_string(), std::fs::read_to_string(&p).unwrap())]
        };
        for (rel, text) in files {
            assert!(!text.contains(NAME), "{sub}/{rel} names {NAME}");
        }
    }
}

/// The checks themselves: a manifest dependency and a use outside the dispatch are found.
#[test]
fn the_checks_find_what_they_look_for() {
    let manifest = "[package]\nname = \"x\"\n[dependencies]\nplumb-related.workspace = true\n\
                    [dev-dependencies]\n# plumb-related = 1\n";
    assert_eq!(
        dependency_lines(manifest, "plumb-related"),
        vec![(
            "[dependencies]".to_string(),
            "plumb-related.workspace = true".to_string()
        )]
    );
    let src = "fn call_tool() {\n    plumb_related::x();\n}\nfn call_related() {\n    plumb_related::y();\n}\n";
    assert_eq!(enclosing_fn(src, 1).as_deref(), Some("call_tool"));
    assert_eq!(enclosing_fn(src, 4).as_deref(), Some("call_related"));
}
