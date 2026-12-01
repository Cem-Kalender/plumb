//! `plumb skill` (009 spec FR-020, FR-023; contracts/cli.md, contracts/skills.md): the shipped
//! workflow skills, listed or printed. Reads no file and needs no corpus. (US3 adds `--install`.)

use std::io::Write;

use plumb_core::output::Envelope;
use plumb_core::skills::SkillResult;

use crate::cli::Cli;
use crate::exit::Exit;

/// Exit 0. An unknown name never gets here: clap refuses it (exit 2).
pub fn run(cli: &Cli, name: Option<&str>, out: &mut dyn Write) -> i32 {
    let result = match name {
        None => SkillResult::listing(),
        Some(n) => match SkillResult::one(n) {
            Some(r) => r,
            None => return Exit::Usage.code(),
        },
    };
    crate::emit(
        cli,
        out,
        || Envelope::new("skill", true, &result, vec![]).to_json(),
        |out| {
            if let Some(skills) = &result.skills {
                for s in skills {
                    let _ = writeln!(out, "{}  {}", s.name, s.description);
                }
            }
            if let Some(body) = &result.body {
                let _ = write!(out, "{body}");
            }
        },
    );
    Exit::Ok.code()
}
