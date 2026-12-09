//! MCP round trip (002 T096; SC-016, research R13): `tools/call status` against a running
//! `plumb mcp` server on the 2,000-file scenario of `plumb_fixtures::scenario` (seed 1; lock,
//! snapshot and one acknowledgement committed; one regulation section edited), written to a
//! temporary directory. Each call reads the corpus from disk, as every tool call does.
//!
//! (l) one `tools/call status` request → response on a running server;
//! (m) cold: process start, `initialize`, `tools/call status`, end of input.
//!
//! Budget: < 2 s per round trip. Before criterion runs, the median of 5 warm round trips is
//! checked against the budget and the benchmark fails above it. A local wall-clock benchmark;
//! CI's `smoke` job times one cold round trip instead and never fails on time (Principle VI).

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group, criterion_main};

const BUDGET: Duration = Duration::from_secs(2);
const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"bench","version":"1"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

fn status_call(id: u64) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"status","arguments":{{}}}}}}"#
    )
}

fn write_corpus(dir: &Path) {
    let s = plumb_fixtures::scenario(1, 2000);
    for (rel, text) in s.disk_files() {
        let p = dir.join("kb").join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

fn spawn(dir: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_plumb"))
        .args(["--root", "kb", "mcp"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("plumb mcp starts")
}

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
}

impl Server {
    fn start(dir: &Path) -> Server {
        let mut child = spawn(dir);
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut s = Server {
            child,
            stdin,
            stdout,
            next: 1,
        };
        s.send(INITIALIZE);
        s.read();
        s.send(INITIALIZED);
        s
    }
    fn send(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").unwrap();
        self.stdin.flush().unwrap();
    }
    fn read(&mut self) -> String {
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        line
    }
    /// One `tools/call status` round trip; the response is checked to be the status result.
    fn status(&mut self) -> String {
        let id = self.next;
        self.next += 1;
        self.send(&status_call(id));
        let r = self.read();
        assert!(
            r.starts_with(&format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"#))
                && r.contains(r#""command":"status""#),
            "{r}"
        );
        r
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn cold(dir: &Path) -> String {
    let mut child = spawn(dir);
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{INITIALIZE}\n{INITIALIZED}\n{}", status_call(1)).unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8(out.stdout).unwrap()
}

fn t096(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    write_corpus(dir.path());
    let mut server = Server::start(dir.path());
    let first = server.status();
    eprintln!(
        "T096 status result: {} characters (review entries: {})",
        first.len(),
        first.matches(r#""passed_on":"#).count()
    );
    let mut times: Vec<Duration> = (0..5)
        .map(|_| {
            let t = Instant::now();
            server.status();
            t.elapsed()
        })
        .collect();
    times.sort();
    eprintln!("T096 warm round trip, median of 5: {:?}", times[2]);
    assert!(
        times[2] < BUDGET,
        "SC-016: tools/call status took {:?} (budget {BUDGET:?})",
        times[2]
    );

    let mut group = c.benchmark_group("t096");
    group.sample_size(20);
    group.bench_function("l_mcp_status_round_trip_2000", |b| {
        b.iter(|| std::hint::black_box(server.status()))
    });
    group.bench_function("m_mcp_cold_status_2000", |b| {
        b.iter(|| std::hint::black_box(cold(dir.path())))
    });
    group.finish();
}

criterion_group!(benches, t096);
criterion_main!(benches);
