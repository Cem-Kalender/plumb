//! `plumb-fixtures generate --seed <n> --files <n> --out <dir>`: write a generated corpus
//! (markdown files, plumb.toml, plumb.lock) to a directory.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: plumb-fixtures generate --seed <u64> --files <n> --out <dir>";
    if args.first().map(String::as_str) != Some("generate") {
        eprintln!("{usage}");
        return ExitCode::from(2);
    }
    let mut seed = None;
    let mut files = None;
    let mut out = None;
    let mut it = args[1..].iter();
    while let Some(flag) = it.next() {
        let value = it.next();
        match (flag.as_str(), value) {
            ("--seed", Some(v)) => seed = v.parse::<u64>().ok(),
            ("--files", Some(v)) => files = v.parse::<usize>().ok(),
            ("--out", Some(v)) => out = Some(PathBuf::from(v)),
            _ => {
                eprintln!("{usage}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(seed), Some(files), Some(out)) = (seed, files, out) else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    let g = plumb_fixtures::generate(seed, files);
    let write = |rel: &str, content: &str| -> std::io::Result<()> {
        let p = out.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(p, content)
    };
    let result = (|| {
        for (path, content) in &g.files {
            write(path, content)?;
        }
        write("plumb.toml", &g.schema)?;
        write("plumb.lock", &g.lock)
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("plumb-fixtures: {e}");
            ExitCode::from(5)
        }
    }
}
