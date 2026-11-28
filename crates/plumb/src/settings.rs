//! Reading and writing the files of `plumb plugin` (002 FR-045c; contracts/plugin.md): only
//! below the project directory (never user-level settings), never through a symbolic link,
//! shared JSON files edited in plumb's keys only, shared text files in plumb's managed block
//! only (spec 005 research R13), every write atomic.

use std::path::Path;

use plumb_core::managed_block::{ManagedBlock, Style, apply, block_lines};
use plumb_core::plugin::{BlockEdit, JsonEdit, edit_json};

/// Why a managed-block file cannot be edited: the message, and `managed-block` for damaged
/// markers (an input error, exit 5; spec 005 data-model.md "Unchanged").
#[derive(Debug)]
pub struct BlockError {
    pub message: String,
    pub code: Option<&'static str>,
}

/// A file with plumb's managed block: its current text and the text with the block created,
/// appended or replaced. Refused when the markers are damaged: plumb never guesses where its
/// block ends.
pub fn block_edit(project: &Path, k: &BlockEdit) -> Result<(Option<String>, String), BlockError> {
    let current = read(project, &k.path).map_err(|message| BlockError {
        message,
        code: None,
    })?;
    let new = apply(current.as_deref(), &k.block()).map_err(|damage| BlockError {
        message: format!(
            "`{}` has {damage}; fix or remove plumb's markers, then run plumb plugin again",
            k.path
        ),
        code: Some("managed-block"),
    })?;
    if k.path.ends_with(".toml") {
        toml_check(&k.path, current.as_deref(), &new, &k.block()).map_err(|message| {
            BlockError {
                message,
                code: None,
            }
        })?;
    }
    Ok((current, new))
}

/// A TOML file with plumb's block (spec 005 research R13, `.codex/config.toml`): parsed before
/// and after the edit. Refused when the current file does not parse, when it defines the block's
/// table (`mcp_servers.plumb`) outside the block, or when the edited file would not parse or
/// would give that table other keys than the block's (user keys after the block without their
/// own table header).
fn toml_check(
    path: &str,
    current: Option<&str>,
    new: &str,
    block: &ManagedBlock,
) -> Result<(), String> {
    let parse = |text: &str| {
        toml::from_str::<toml::Table>(text).map_err(|e| e.message().replace('\n', " "))
    };
    let at = |t: &toml::Table| t.get("mcp_servers").and_then(|m| m.get("plumb")).cloned();
    if let Some(current) = current {
        // The file without plumb's lines (an empty block: its markers are comments).
        let outside = apply(
            Some(current),
            &ManagedBlock {
                style: block.style,
                content: Vec::new(),
            },
        )
        .map_err(|d| format!("`{path}` has {d}"))?;
        let outside = parse(&outside).map_err(|e| {
            format!("`{path}` is not valid TOML ({e}); fix it, then run plumb plugin again")
        })?;
        if at(&outside).is_some() {
            return Err(format!(
                "`{path}` defines `mcp_servers.plumb` outside plumb's block; remove that definition (plumb plugin writes it inside its block), then run plumb plugin again"
            ));
        }
    }
    let own = parse(&apply(None, block).expect("a new file has no damaged markers"))
        .expect("plumb's block is valid TOML");
    let edited = parse(new).map_err(|e| {
        format!("`{path}` would not be valid TOML with plumb's block ({e}); fix it, then run plumb plugin again")
    })?;
    if at(&edited) != at(&own) {
        return Err(format!(
            "`{path}` with plumb's block would give `mcp_servers.plumb` other keys than the block's; start the lines after plumb's block with their own table header, then run plumb plugin again"
        ));
    }
    Ok(())
}

/// Whether the managed block in `current` already is the one in `new`, compared by the block's
/// text (line breaks and the rest of the file do not matter).
pub fn block_match(current: Option<&str>, new: &str, style: Style) -> bool {
    current.is_some_and(|c| {
        matches!(
            (block_lines(c, style), block_lines(new, style)),
            (Ok(Some(a)), Ok(Some(b))) if a == b
        )
    })
}

/// The current text of `rel` below `project` (`None`: absent). Refused when any existing part
/// of the path below the project directory is a symbolic link, or it is not a regular UTF-8
/// file.
pub fn read(project: &Path, rel: &str) -> Result<Option<String>, String> {
    crate::fs::check_no_symlinks(project, rel)?;
    crate::fs::read_optional(&project.join(rel)).map_err(|e| format!("`{rel}`: {e}"))
}

/// A shared JSON file: its current text and the text with plumb's keys applied. Refused when
/// the file is not valid JSON (or not an object, or a plumb key has another type): plumb never
/// rewrites what it cannot parse.
pub fn edit(project: &Path, e: &JsonEdit) -> Result<(Option<String>, String), String> {
    let current = read(project, &e.path)?;
    let new = edit_json(current.as_deref(), &e.ops).map_err(|why| {
        format!(
            "`{}` is {why}; fix or remove it, then run plumb plugin again",
            e.path
        )
    })?;
    Ok((current, new))
}

/// Whether plumb's keys in `current` already have the values `new` has: compared as JSON values
/// (key order and formatting do not matter).
pub fn keys_match(current: Option<&str>, new: &str) -> bool {
    let parse = |s: &str| serde_json::from_str::<serde_json::Value>(s).ok();
    current
        .and_then(parse)
        .is_some_and(|c| Some(c) == parse(new))
}

/// Write `content` to `rel` below `project`: missing directories created, then the shared
/// atomic writer (temporary file and rename; a symbolic link target is refused).
pub fn write(project: &Path, rel: &str, content: &str) -> Result<(), String> {
    crate::fs::check_no_symlinks(project, rel)?;
    let path = project.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("`{rel}`: cannot create its directory: {}", e.kind()))?;
    }
    // A directory created just now cannot be a link; check again for a race-free answer on
    // the parts that existed.
    crate::fs::check_no_symlinks(project, rel)?;
    crate::fs::write_atomic(&path, content).map_err(|e| format!("`{rel}`: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEGIN: &str =
        "<!-- >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>> -->";
    const END: &str = "<!-- <<< plumb <<< -->";

    fn agents(lines: &[&str]) -> BlockEdit {
        BlockEdit {
            path: "AGENTS.md".into(),
            style: Style::Markdown,
            head: vec!["Read the plumb skill.".into()],
            lines: lines.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Spec 005 T015: read, compare and write a managed block through the shared writer; the
    /// user's text is kept; `--check` compares the block text only.
    #[test]
    fn block_edit_write_and_check() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let k = agents(&["Host line."]);
        let (current, new) = block_edit(p, &k).unwrap();
        assert_eq!(current, None);
        assert_eq!(
            new,
            format!("{BEGIN}\nRead the plumb skill.\nHost line.\n{END}\n")
        );
        assert!(!block_match(current.as_deref(), &new, Style::Markdown));
        std::fs::write(p.join("AGENTS.md"), "# Team rules\r\nBe kind.\r\n").unwrap();
        let (current, new) = block_edit(p, &k).unwrap();
        assert_eq!(current.as_deref(), Some("# Team rules\r\nBe kind.\r\n"));
        assert_eq!(
            new,
            format!(
                "# Team rules\r\nBe kind.\r\n\r\n{BEGIN}\r\nRead the plumb skill.\r\nHost line.\r\n{END}\r\n"
            )
        );
        write(p, &k.path, &new).unwrap();
        assert_eq!(std::fs::read_to_string(p.join("AGENTS.md")).unwrap(), new);
        // Up to date: the same text again; user edits outside the block still match.
        let (current, again) = block_edit(p, &k).unwrap();
        assert_eq!(again, new);
        assert!(block_match(current.as_deref(), &again, Style::Markdown));
        let edited = format!("Moved to the top.\n{new}More user text.\n");
        assert!(block_match(Some(&edited), &again, Style::Markdown));
        // Another host line: differs.
        let (_, other) = block_edit(p, &agents(&["Other line."])).unwrap();
        assert!(!block_match(Some(&new), &other, Style::Markdown));
    }

    /// Damaged markers are refused with the code `managed-block`; a symbolic link is refused as
    /// for every plumb file (no code), and nothing is read through it.
    #[test]
    fn damaged_markers_and_links_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        std::fs::write(p.join("AGENTS.md"), format!("User.\n{BEGIN}\nold\n")).unwrap();
        let e = block_edit(p, &agents(&[])).unwrap_err();
        assert_eq!(e.code, Some("managed-block"));
        assert_eq!(
            e.message,
            "`AGENTS.md` has a plumb begin marker without an end marker; fix or remove plumb's markers, then run plumb plugin again"
        );
        #[cfg(unix)]
        {
            std::fs::remove_file(p.join("AGENTS.md")).unwrap();
            std::fs::write(p.join("elsewhere.md"), "x\n").unwrap();
            std::os::unix::fs::symlink(p.join("elsewhere.md"), p.join("AGENTS.md")).unwrap();
            let e = block_edit(p, &agents(&[])).unwrap_err();
            assert_eq!(e.code, None);
            assert!(e.message.contains("symbolic link"), "{}", e.message);
            assert!(write(p, "AGENTS.md", "y\n").is_err());
            assert_eq!(
                std::fs::read_to_string(p.join("elsewhere.md")).unwrap(),
                "x\n"
            );
        }
    }
}
