use std::io::{self, Write};

use plumb::Env;
use plumb::fs::WalkdirLister;

fn main() {
    let cwd = std::env::current_dir().unwrap_or_else(|e| {
        eprintln!(
            "plumb: cannot determine the working directory: {}",
            e.kind()
        );
        std::process::exit(plumb::exit::Exit::Input.code());
    });
    let env = Env {
        cwd,
        lister: &WalkdirLister,
        threads: None,
        // Read for `hook` only (002 FR-029); `--project-dir` overrides it. An empty value counts
        // as unset.
        claude_project_dir: std::env::var_os("CLAUDE_PROJECT_DIR")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from),
        // Read by `plumb skill --install` only, when `--home` is absent (009 FR-024). An empty
        // value counts as unset.
        home: std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from),
    };
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    let code = plumb::run_io(
        std::env::args_os(),
        &env,
        &mut io::stdin().lock(),
        &mut out,
        &mut err,
    );
    let _ = out.flush();
    std::process::exit(code);
}
