//! `plumb skill` (009 spec FR-020, FR-023–FR-025; contracts/cli.md, contracts/skills.md): the
//! shipped workflow skills, listed, printed, or installed into every user-level skill folder of
//! the host registry. Needs no corpus.

use std::io::Write;
use std::path::{Path, PathBuf};

use plumb_core::guide::CheckStatus;
use plumb_core::output::{Envelope, OutputError};
use plumb_core::skills::{ForeignKind, Found, InstallAction, SkillResult, plan_install};

use crate::Env;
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

/// The message of a `no-home` error without a home.
pub const NO_HOME: &str = "no home directory: neither --home nor HOME (USERPROFILE on Windows) is set; run `plumb skill --install --home <dir>`";

/// The message of a `skill-foreign` error for a `SKILL.md` that is not a regular UTF-8 file.
pub const SKILL_NOT_REGULAR: &str = "this SKILL.md is not a regular UTF-8 file (a symbolic link, a folder, or not UTF-8), so plumb does not write it; move its folder elsewhere, then run `plumb skill --install` again";

/// The message of a `skill-foreign` error for a `plumb-<name>` entry that is not a folder.
pub const SKILL_NOT_FOLDER: &str = "this is not a folder (a file or a symbolic link), so plumb does not write below it; move it elsewhere, then run `plumb skill --install` again";

/// The message of a `skill-foreign` error for a regular `SKILL.md` that plumb did not write.
pub const SKILL_FOREIGN: &str = "this SKILL.md was not written by plumb (its frontmatter has no `metadata.generator: plumb`), so plumb does not overwrite it; move its folder elsewhere, then run `plumb skill --install` again";

/// The `--check` summary when every installed file matches.
pub const CHECK_MATCH: &str = "the installed skills match this plumb";

/// The `--check` summary otherwise.
pub const CHECK_MISMATCH: &str =
    "the installed skills differ from this plumb: run `plumb skill --install`";

/// `plumb skill --install [--check] [--home <dir>]`: exit 0 written or matching, 1 a `--check`
/// mismatch, 5 `no-home`, `skill-foreign` or a read or write error (contracts/cli.md).
pub fn run_install(
    cli: &Cli,
    env: &Env<'_>,
    check: bool,
    home: Option<&Path>,
    out: &mut dyn Write,
) -> i32 {
    let home: PathBuf = match (home, &env.home) {
        (Some(h), _) => crate::context::lexical(&env.cwd.join(h)),
        (None, Some(h)) => h.clone(),
        (None, None) => return fail(cli, out, vec![error("no-home", None, NO_HOME.into())]),
    };
    if !home.is_dir() {
        let message = format!(
            "no home directory: {} is not a directory; run `plumb skill --install --home <dir>` with an existing directory",
            slash(&home)
        );
        return fail(cli, out, vec![error("no-home", None, message)]);
    }
    let folders = crate::hook::hosts::user_skill_dirs();
    let found = match survey(&home, &folders) {
        Ok(f) => f,
        Err(e) => return fail(cli, out, vec![*e]),
    };
    let plan = plan_install(&folders, &found, env!("CARGO_PKG_VERSION"), check);
    if !plan.foreign.is_empty() {
        let errors = plan
            .foreign
            .iter()
            .map(|f| {
                let message = match f.kind {
                    ForeignKind::NotPlumbs => SKILL_FOREIGN,
                    ForeignKind::NotRegular => SKILL_NOT_REGULAR,
                    ForeignKind::NotFolder => SKILL_NOT_FOLDER,
                };
                error("skill-foreign", Some(f.path.clone()), message.into())
            })
            .collect();
        return fail(cli, out, errors);
    }
    if !check && let Err(e) = apply(&home, &plan) {
        return fail(cli, out, vec![*e]);
    }
    let status = check.then(|| {
        if plan.matches() {
            CheckStatus::Match
        } else {
            CheckStatus::Mismatch
        }
    });
    let result = SkillResult {
        files: Some(plan.files.clone()),
        check: status,
        ..SkillResult::default()
    };
    let skills = plumb_core::skills::list().len();
    crate::emit(
        cli,
        out,
        || Envelope::new("skill", true, &result, vec![]).to_json(),
        |out| {
            for f in &plan.files {
                let _ = writeln!(out, "{} {}", f.action.as_str(), f.path);
            }
            let _ = match status {
                None => writeln!(
                    out,
                    "installed {} in {}",
                    count(skills, "skill"),
                    count(folders.len(), "folder")
                ),
                Some(CheckStatus::Match) => writeln!(out, "{CHECK_MATCH}"),
                Some(CheckStatus::Mismatch) => writeln!(out, "{CHECK_MISMATCH}"),
            };
        },
    );
    match status {
        Some(CheckStatus::Mismatch) => Exit::Negative.code(),
        _ => Exit::Ok.code(),
    }
}

/// Every existing `<folder>/plumb-*/SKILL.md` below `home`, relative to it with `/`. Only those
/// folders are read; nothing else below the home.
fn survey(home: &Path, folders: &[&str]) -> Result<Vec<(String, Found)>, Box<OutputError>> {
    let unreadable = |rel: &str, e: std::io::Error| {
        Box::new(error(
            "",
            Some(rel.to_string()),
            format!("cannot read: {}", e.kind()),
        ))
    };
    let mut found = Vec::new();
    for folder in folders {
        let entries = match std::fs::read_dir(home.join(folder)) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(unreadable(folder, e)),
        };
        for entry in entries {
            let entry = entry.map_err(|e| unreadable(folder, e))?;
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !name.starts_with("plumb-") {
                continue;
            }
            let rel = format!("{folder}/{name}/SKILL.md");
            match std::fs::symlink_metadata(entry.path()) {
                Ok(m) if m.is_dir() => {}
                // A symbolic link or a file named `plumb-<name>`: never plumb's.
                Ok(_) => {
                    found.push((rel, Found::NotFolder));
                    continue;
                }
                Err(e) => return Err(unreadable(&rel, e)),
            }
            let file = entry.path().join("SKILL.md");
            match std::fs::symlink_metadata(&file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Ok(m) if m.is_file() => match std::fs::read(&file) {
                    Ok(bytes) => found.push((
                        rel,
                        String::from_utf8(bytes).map_or(Found::Other, Found::File),
                    )),
                    Err(e) => return Err(unreadable(&rel, e)),
                },
                Ok(_) => found.push((rel, Found::Other)),
                Err(e) => return Err(unreadable(&rel, e)),
            }
        }
    }
    Ok(found)
}

/// Write and remove what the plan says, each file atomically (temp file and rename). A failure
/// midway is exit 5; running install again repairs it.
fn apply(home: &Path, plan: &plumb_core::skills::InstallPlan) -> Result<(), Box<OutputError>> {
    let failed = |rel: &str, what: &str, e: std::io::Error| {
        Box::new(error(
            "",
            Some(rel.to_string()),
            format!("cannot {what}: {}", e.kind()),
        ))
    };
    for (rel, text) in &plan.writes {
        let target = home.join(rel);
        let parent = target.parent().expect("a skill folder");
        std::fs::create_dir_all(parent).map_err(|e| failed(rel, "create the folder", e))?;
        let tmp = crate::fs::write_temp(&target, text, 0)
            .map_err(|m| Box::new(error("", Some(rel.clone()), m)))?;
        if let Err(e) = std::fs::rename(&tmp, &target) {
            let _ = std::fs::remove_file(&tmp);
            return Err(failed(rel, "write the file", e));
        }
    }
    for f in &plan.files {
        if f.action != InstallAction::Removed {
            continue;
        }
        let target = home.join(&f.path);
        std::fs::remove_file(&target).map_err(|e| failed(&f.path, "remove the file", e))?;
        // The folder goes too, only when nothing else is in it.
        if let Some(dir) = target.parent() {
            let _ = std::fs::remove_dir(dir);
        }
    }
    Ok(())
}

/// An `input` error with an optional `code` (empty: none) and a home-relative path.
fn error(code: &str, path: Option<String>, message: String) -> OutputError {
    let mut e = OutputError::new("input", message);
    e.path = path;
    if !code.is_empty() {
        e.code = Some(code.to_string());
    }
    e
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Exit 5 with `errors` (sorted): `result` is `null`, and nothing was written (a write error
/// midway excepted).
fn fail(cli: &Cli, out: &mut dyn Write, mut errors: Vec<OutputError>) -> i32 {
    errors.sort();
    crate::emit(
        cli,
        out,
        || Envelope::new("skill", false, serde_json::Value::Null, errors.clone()).to_json(),
        |out| {
            for e in &errors {
                let _ = writeln!(out, "{}", crate::render::error_line(e));
            }
        },
    );
    Exit::Input.code()
}
