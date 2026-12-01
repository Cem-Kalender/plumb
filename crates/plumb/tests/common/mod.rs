//! CLI test harness (T026): run plumb in-process with an injected directory listing and a
//! fixed rayon pool size, and assert byte-identical output across listings and thread counts.
//! Shuffling at `Corpus` level would prove nothing (`Corpus.files` is a `BTreeMap`); here the
//! listing order and the scheduling really vary.

#![allow(dead_code)]

pub mod hosts;
pub mod shipped_text;

use std::path::{Path, PathBuf};

use plumb::Env;
use plumb::fs::{Listed, Lister, TreeEntry, WalkdirLister};

/// A listing permuted by a seeded xorshift (no RNG crate needed; reproducible).
pub struct ShuffledLister {
    pub seed: u64,
}

impl ShuffledLister {
    fn shuffle<T>(&self, v: &mut [T]) {
        let mut x = self.seed | 1;
        for i in (1..v.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            v.swap(i, (x % (i as u64 + 1)) as usize);
        }
    }
}

impl Lister for ShuffledLister {
    fn list(&self, root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<Listed> {
        let mut v = WalkdirLister.list(root, prune);
        self.shuffle(&mut v);
        v
    }

    /// 009: the no-follow tree listing of `plumb init`, shuffled the same way.
    fn list_tree(&self, root: &Path, prune: &dyn Fn(&Path) -> bool) -> Vec<TreeEntry> {
        let mut v = plumb::fs::walk_tree(root, prune);
        self.shuffle(&mut v);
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
        home: None,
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

/// `text` with every occurrence of the directories `dirs` replaced by `placeholder`: the path as
/// written, and as it appears inside a JSON string and inside a JSON string within a JSON string
/// (an MCP tool result's text). On Windows the path also appears without the `\\?\` prefix a
/// canonicalized path carries, the path separators after the placeholder are written `/` (as
/// the goldens, made on Unix, have them), and the filesystem root a search reached
/// ("up to `C:\`") is written `/`. On Unix only the directories are replaced.
pub fn redact_dir(text: &str, dirs: &[&Path], placeholder: &str) -> String {
    let esc = |s: &str| {
        let q = serde_json::to_string(s).unwrap();
        q[1..q.len() - 1].to_string()
    };
    // (form, separator as it appears in that form), longest first
    let mut forms: Vec<(String, String)> = Vec::new();
    let mut roots: Vec<String> = Vec::new();
    for d in dirs {
        let raw = d.to_string_lossy().into_owned();
        let mut variants = vec![raw.clone()];
        if let Some(short) = raw.strip_prefix(r"\\?\") {
            variants.push(short.to_string());
        }
        for v in variants {
            if cfg!(windows)
                && let Some(root) = Path::new(&v).ancestors().last()
            {
                roots.push(root.to_string_lossy().into_owned());
            }
            let (mut f, mut sep) = (v, std::path::MAIN_SEPARATOR.to_string());
            for _ in 0..3 {
                forms.push((f.clone(), sep.clone()));
                f = esc(&f);
                sep = esc(&sep);
            }
        }
    }
    forms.sort_by_key(|f| std::cmp::Reverse(f.0.len()));
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'scan: while !rest.is_empty() {
        for (form, sep) in &forms {
            if let Some(after) = rest.strip_prefix(form.as_str()) {
                out.push_str(placeholder);
                rest = after;
                // the rest of the path, with `/` for the separator (Windows only; on Unix it
                // already is `/`)
                if cfg!(windows) {
                    while let Some(after) = rest.strip_prefix(sep.as_str()) {
                        let n = after
                            .find(|c: char| !(c.is_alphanumeric() || "._-~".contains(c)))
                            .unwrap_or(after.len());
                        if n == 0 {
                            break;
                        }
                        out.push('/');
                        out.push_str(&after[..n]);
                        rest = &after[n..];
                    }
                }
                continue 'scan;
            }
        }
        let c = rest.chars().next().unwrap();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    for root in roots {
        let (mut f, mut i) = (root, 0);
        while i < 3 {
            out = out.replace(&format!("up to `{f}`"), "up to `/`");
            f = esc(&f);
            i += 1;
        }
    }
    out
}

/// Apply a unified diff (`--- a/<path>`, `+++ b/<path>`, `@@ … @@` hunks) to the files below
/// `dir`. Each hunk is located by its old lines (context and removed lines), searched from the
/// end of the previous hunk; the line numbers in `@@` are not used, so a hunk may leave out
/// leading context that differs between platforms. Panics when a hunk does not apply.
pub fn apply_patch(dir: &Path, patch: &str) {
    let mut lines = patch.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(path) = line.strip_prefix("--- a/") else {
            continue;
        };
        let next = lines.next().unwrap_or_default();
        assert!(
            next.starts_with("+++ b/"),
            "patch for {path}: no `+++` line"
        );
        let file = dir.join(path);
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut have: Vec<String> = text.lines().map(str::to_string).collect();
        let mut from = 0;
        while lines.peek().is_some_and(|l| l.starts_with("@@")) {
            lines.next();
            let (mut old, mut new) = (Vec::new(), Vec::new());
            while let Some(l) = lines.peek() {
                if l.starts_with("@@") || l.starts_with("--- a/") {
                    break;
                }
                let l = lines.next().unwrap();
                match l.split_at(l.len().min(1)) {
                    (" ", rest) | ("", rest) => {
                        old.push(rest.to_string());
                        new.push(rest.to_string());
                    }
                    ("-", rest) => old.push(rest.to_string()),
                    ("+", rest) => new.push(rest.to_string()),
                    _ => panic!("patch for {path}: unexpected line {l:?}"),
                }
            }
            let at = (from..=have.len().saturating_sub(old.len()))
                .find(|&i| have[i..].starts_with(&old))
                .unwrap_or_else(|| panic!("patch for {path}: hunk does not apply:\n{old:#?}"));
            have.splice(at..at + old.len(), new.iter().cloned());
            from = at + new.len();
        }
        let mut out = have.join("\n");
        if text.ends_with('\n') {
            out.push('\n');
        }
        std::fs::write(&file, out).unwrap();
    }
}

/// The words of a POSIX shell command line (`'…'`, `"…"` and `\` escapes; no expansion), as
/// the adopt commands of `plumb init` quote their patterns.
pub fn shell_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                has = true;
                for d in chars.by_ref() {
                    if d == '\'' {
                        break;
                    }
                    cur.push(d);
                }
            }
            '"' => {
                has = true;
                while let Some(d) = chars.next() {
                    match d {
                        '"' => break,
                        '\\' => cur.extend(chars.next()),
                        _ => cur.push(d),
                    }
                }
            }
            '\\' => {
                has = true;
                cur.extend(chars.next());
            }
            c if c.is_whitespace() => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                has = true;
                cur.push(c);
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}
