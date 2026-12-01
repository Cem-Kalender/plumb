//! `plumb init` wall clock (009 T040; SC-005, local only, not a merge gate): the whole command —
//! the walk with `.gitignore` rules, reading every markdown file's frontmatter, the draft and
//! writing `plumb.toml` — on the generated 2,000-file corpus (`plumb_fixtures::generate(1,
//! 2000)`) written to a temporary directory without its `plumb.toml`. Each iteration runs the
//! release binary and removes the `plumb.toml` it wrote, so the next run starts from the same
//! files.
//!
//! Target: < 2 s on the reference laptop. Before criterion runs, the median of 5 runs is printed
//! with the target.

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group, criterion_main};

const TARGET: Duration = Duration::from_secs(2);

fn write_corpus(dir: &Path) {
    let g = plumb_fixtures::generate(1, 2000);
    for (rel, text) in &g.files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

/// One `plumb init`; the draft it wrote is removed afterwards.
fn init(dir: &Path) -> usize {
    let out = Command::new(env!("CARGO_BIN_EXE_plumb"))
        .arg("init")
        .current_dir(dir)
        .output()
        .expect("plumb init starts");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let toml = dir.join("plumb.toml");
    let n = std::fs::metadata(&toml).unwrap().len() as usize;
    std::fs::remove_file(toml).unwrap();
    n
}

fn t040(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    write_corpus(dir.path());
    let n = init(dir.path());
    eprintln!("T040 plumb init: draft of {n} bytes");
    let mut times: Vec<Duration> = (0..5)
        .map(|_| {
            let t = Instant::now();
            init(dir.path());
            t.elapsed()
        })
        .collect();
    times.sort();
    eprintln!(
        "T040 plumb init, median of 5: {:?} (SC-005 target {TARGET:?})",
        times[2]
    );

    let mut group = c.benchmark_group("t040");
    group.sample_size(10);
    group.bench_function("init_2000", |b| {
        b.iter(|| std::hint::black_box(init(dir.path())))
    });
    group.finish();
}

criterion_group!(benches, t040);
criterion_main!(benches);
