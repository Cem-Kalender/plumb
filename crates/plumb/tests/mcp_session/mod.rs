//! Recorded MCP sessions (002 T063, T070): goldens in `tests/fixtures/mcp/`, a stdin that
//! applies file changes between lines, and an in-process server run with a timeout. Shared by
//! `mcp.rs` and `determinism.rs`.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use plumb::Env;
use serde_json::Value;

/// `tests/fixtures/<name>` at the repository root.
pub fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

pub const TIMEOUT: Duration = Duration::from_secs(120);

/// Run `f` on a thread; fail the test instead of hanging.
pub fn guarded<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(TIMEOUT)
        .expect("the MCP server did not finish in time")
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

/// A project directory with a copy of the invoicing corpus at `kb/`.
pub fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), &dir.path().join("kb"));
    dir
}

/// One session step from a golden line.
pub enum Step {
    /// Bytes the client sends (one line).
    Send(String),
    /// A file change in the project directory before the next line is sent.
    Write {
        path: String,
        content: Option<String>,
        append: Option<String>,
    },
}

/// stdin that yields one line per read and applies file changes between lines, so a change
/// happens after the server answered everything before it.
pub struct Steps {
    dir: PathBuf,
    steps: VecDeque<Step>,
    cur: Vec<u8>,
    at: usize,
}

impl Read for Steps {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.at == self.cur.len() {
            match self.steps.pop_front() {
                None => return Ok(0),
                Some(Step::Send(line)) => {
                    self.cur = format!("{line}\n").into_bytes();
                    self.at = 0;
                }
                Some(Step::Write {
                    path,
                    content,
                    append,
                }) => {
                    let p = self.dir.join(path);
                    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                    if let Some(c) = content {
                        std::fs::write(&p, c).unwrap();
                    }
                    if let Some(a) = append {
                        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
                        f.write_all(a.as_bytes()).unwrap();
                    }
                }
            }
        }
        let n = buf.len().min(self.cur.len() - self.at);
        buf[..n].copy_from_slice(&self.cur[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

pub struct Session {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Run `plumb <args> mcp` in `dir` (also the project directory) with the given steps.
pub fn serve(
    args: &[&str],
    dir: &Path,
    steps: Vec<Step>,
    threads: Option<usize>,
    lister: &'static (dyn plumb::fs::Lister + Send + Sync),
) -> Session {
    let dir = dir.to_path_buf();
    let mut full: Vec<String> = vec!["plumb".into()];
    full.extend(args.iter().map(|s| s.to_string()));
    full.push("mcp".into());
    guarded(move || {
        let env = Env {
            cwd: dir.clone(),
            lister,
            threads,
            claude_project_dir: Some(dir.clone()),
            home: None,
        };
        let mut stdin = Steps {
            dir,
            steps: steps.into(),
            cur: Vec::new(),
            at: 0,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = plumb::run_io(full, &env, &mut stdin, &mut out, &mut err);
        Session {
            code,
            stdout: String::from_utf8(out).unwrap(),
            stderr: String::from_utf8(err).unwrap(),
        }
    })
}

pub fn golden_path(name: &str) -> PathBuf {
    fixture_dir("mcp").join(format!("{name}.jsonl"))
}

/// The golden's input steps and the expected stdout. Lines: `{"send": <message>}` (sent
/// compact), `{"send_raw": "<line>"}`, `{"write": {"path", "content"|"append"}}` (relative to
/// the project directory) and `{"recv": <message>}` (expected compact, in order). `subst`
/// replaces whole JSON strings in `recv` (e.g. `"$TOOLS_LIST"`) by JSON values.
pub fn golden(name: &str, subst: &[(&str, Value)]) -> (Vec<Step>, String) {
    let text = std::fs::read_to_string(golden_path(name)).unwrap();
    let mut steps = Vec::new();
    let mut expected = String::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("{name}.jsonl line {}: {e}", i + 1));
        if let Some(m) = v.get("send") {
            steps.push(Step::Send(m.to_string()));
        } else if let Some(raw) = v.get("send_raw") {
            steps.push(Step::Send(raw.as_str().unwrap().to_string()));
        } else if let Some(w) = v.get("write") {
            steps.push(Step::Write {
                path: w["path"].as_str().unwrap().to_string(),
                content: w.get("content").map(|c| c.as_str().unwrap().to_string()),
                append: w.get("append").map(|c| c.as_str().unwrap().to_string()),
            });
        } else if let Some(m) = v.get("recv") {
            let mut s = m.to_string();
            for (k, val) in subst {
                s = s.replace(&format!("\"{k}\""), &val.to_string());
            }
            expected.push_str(&s);
            expected.push('\n');
        } else {
            panic!("{name}.jsonl line {}: unknown step", i + 1);
        }
    }
    (steps, expected)
}
