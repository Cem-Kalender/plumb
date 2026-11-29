//! `plumb-fixtures generate --seed <n> --files <n> [--broken | --scenario | --mentions | --onboarding] --out <dir>`:
//! write a generated corpus (markdown files, plumb.toml, plumb.lock, plumb.snapshot; with
//! `--broken` also `manifest.json`; with `--scenario` the 002 benchmark scenario instead: one
//! section edited and plumb.acks with an acknowledgement whose review is passed on,
//! `plumb_fixtures::scenario`; with `--mentions` the 003 corpus with `code` fields and text
//! naming other items, `plumb_fixtures::with_mentions`; with `--onboarding` the 006 corpus of an
//! existing knowledge base, `plumb_fixtures::onboarding`).
//! `plumb-fixtures planted --seed <n> --files <n>`: print what `--onboarding` planted (JSON
//! lines, one occurrence each), to check a hand-written truth set against the corpus text.
//! `plumb-fixtures compare <manifest.json> <validate.json>`: check that `plumb validate
//! --format json` reported exactly the manifest's findings (SC-001).

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: plumb-fixtures generate --seed <u64> --files <n> [--broken | --scenario | --mentions | --onboarding] --out <dir>\n       plumb-fixtures planted --seed <u64> --files <n>\n       plumb-fixtures compare <manifest.json> <validate.json>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("generate") => generate(&args[1..]),
        Some("compare") => compare(&args[1..]),
        Some("planted") => planted(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn generate(args: &[String]) -> ExitCode {
    let (mut seed, mut files, mut out, mut broken, mut scenario) = (None, None, None, false, false);
    let (mut mentions, mut onboarding) = (false, false);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--broken" => broken = true,
            "--scenario" => scenario = true,
            "--mentions" => mentions = true,
            "--onboarding" => onboarding = true,
            "--seed" => seed = it.next().and_then(|v| v.parse::<u64>().ok()),
            "--files" => files = it.next().and_then(|v| v.parse::<usize>().ok()),
            "--out" => out = it.next().map(PathBuf::from),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(seed), Some(files), Some(out)) = (seed, files, out) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if usize::from(broken) + usize::from(scenario) + usize::from(mentions) + usize::from(onboarding)
        > 1
    {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if scenario {
        let s = plumb_fixtures::scenario(seed, files);
        let result = s.disk_files().iter().try_for_each(|(rel, content)| {
            let p = out.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(p, content)
        });
        println!("edited: {}", s.edited);
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("plumb-fixtures: {e}");
                ExitCode::from(5)
            }
        };
    }
    let (g, manifest) = if broken {
        let b = plumb_fixtures::broken(seed, files);
        (b.generated, Some(b.manifest))
    } else if mentions {
        (plumb_fixtures::with_mentions(seed, files), None)
    } else if onboarding {
        (plumb_fixtures::onboarding(seed, files).generated, None)
    } else {
        (plumb_fixtures::generate(seed, files), None)
    };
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
        write("plumb.lock", &g.lock)?;
        write("plumb.snapshot", &g.snapshot)?;
        if let Some(m) = &manifest {
            let mut json = serde_json::to_string_pretty(m).expect("manifest serializes");
            json.push('\n');
            write("manifest.json", &json)?;
        }
        Ok::<(), std::io::Error>(())
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("plumb-fixtures: {e}");
            ExitCode::from(5)
        }
    }
}

fn planted(args: &[String]) -> ExitCode {
    let (mut seed, mut files) = (None, None);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--seed" => seed = it.next().and_then(|v| v.parse::<u64>().ok()),
            "--files" => files = it.next().and_then(|v| v.parse::<usize>().ok()),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(seed), Some(files)) = (seed, files) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    for p in plumb_fixtures::onboarding(seed, files).planted {
        println!("{}", serde_json::to_string(&p).expect("planted serializes"));
    }
    ExitCode::SUCCESS
}

fn compare(args: &[String]) -> ExitCode {
    let [manifest, validate] = args else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    let (m, v) = match (read(manifest), read(validate)) {
        (Ok(m), Ok(v)) => (m, v),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("plumb-fixtures: {e}");
            return ExitCode::from(5);
        }
    };
    let manifest: Vec<plumb_fixtures::Expected> = match serde_json::from_str(&m) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("plumb-fixtures: {manifest}: {e}");
            return ExitCode::from(5);
        }
    };
    let (missing, unexpected) = plumb_fixtures::compare(&manifest, &v);
    for e in &missing {
        println!("missing:    {} {}:{} [{}]", e.rule, e.path, e.line, e.value);
    }
    for e in &unexpected {
        println!("unexpected: {} {}:{} [{}]", e.rule, e.path, e.line, e.value);
    }
    println!(
        "{} expected, {} missing, {} unexpected",
        manifest.len(),
        missing.len(),
        unexpected.len()
    );
    if missing.is_empty() && unexpected.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
