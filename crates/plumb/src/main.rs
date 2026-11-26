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
