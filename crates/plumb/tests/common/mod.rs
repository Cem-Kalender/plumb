//! CLI test harness (T026): run plumb in-process with an injected directory listing and a
//! fixed rayon pool size, and assert byte-identical output across listings and thread counts.
//! Shuffling at `Corpus` level would prove nothing (`Corpus.files` is a `BTreeMap`); here the
//! listing order and the scheduling really vary.

#![allow(dead_code)]

pub mod hosts;

use std::path::{Path, PathBuf};

use plumb::Env;
use plumb::fs::{Listed, Lister, WalkdirLister};

/// A listing permuted by a seeded xorshift (no RNG crate needed; reproducible).
pub struct ShuffledLister {
    pub seed: u64,
}

impl Lister for ShuffledLister {
    fn list(&self, root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<Listed> {
        let mut v = WalkdirLister.list(root, prune);
        let mut x = self.seed | 1;
        for i in (1..v.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            v.swap(i, (x % (i as u64 + 1)) as usize);
        }
        v
    }
}

pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Run `plumb <args>` in `cwd` with the given lister and pool size.
pub fn run_cli(args: &[&str], cwd: &Path, lister: &dyn Lister, threads: Option<usize>) -> Output {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister,
        threads,
        claude_project_dir: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run(full, &env, &mut out, &mut err);
    Output {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

/// Run the command with (a) the real listing and 1 thread, (b) two shuffled listings with 8
/// and 1 threads, and (c) the real listing with 8 threads; all outputs and exit codes must be
/// byte-identical. Returns the output.
pub fn assert_deterministic(args: &[&str], cwd: &Path) -> Output {
    let base = run_cli(args, cwd, &WalkdirLister, Some(1));
    let variants: [(&dyn Lister, usize); 3] = [
        (&ShuffledLister { seed: 0x9e37_79b9 }, 8),
        (&ShuffledLister { seed: 42 }, 1),
        (&WalkdirLister, 8),
    ];
    for (lister, threads) in variants {
        let other = run_cli(args, cwd, lister, Some(threads));
        assert_eq!(
            base.code, other.code,
            "exit code differs ({threads} threads) for {args:?}"
        );
        assert_eq!(
            base.stdout, other.stdout,
            "stdout differs ({threads} threads) for {args:?}"
        );
        assert_eq!(
            base.stderr, other.stderr,
            "stderr differs ({threads} threads) for {args:?}"
        );
    }
    base
}

/// `tests/fixtures/<name>` at the repository root.
pub fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

/// Write a generated corpus to a fresh temporary directory.
pub fn generated_corpus(seed: u64, files: usize) -> tempfile::TempDir {
    let g = plumb_fixtures::generate(seed, files);
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, content: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    };
    for (p, c) in &g.files {
        write(p, c);
    }
    write("plumb.toml", &g.schema);
    write("plumb.lock", &g.lock);
    write("plumb.snapshot", &g.snapshot);
    dir
}

/// Write a generated broken corpus (with `manifest.json`) to a fresh temporary directory.
pub fn generated_broken_corpus(seed: u64, files: usize) -> tempfile::TempDir {
    let b = plumb_fixtures::broken(seed, files);
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, content: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    };
    for (p, c) in &b.generated.files {
        write(p, c);
    }
    write("plumb.toml", &b.generated.schema);
    write("plumb.lock", &b.generated.lock);
    write("plumb.snapshot", &b.generated.snapshot);
    let mut m = serde_json::to_string_pretty(&b.manifest).unwrap();
    m.push('\n');
    write("manifest.json", &m);
    dir
}
