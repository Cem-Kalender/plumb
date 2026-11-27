//! Reading and writing the files of `plumb plugin` (002 FR-045c; contracts/plugin.md): only
//! below the project directory (never user-level settings), never through a symbolic link,
//! shared JSON files edited in plumb's keys only, every write atomic.

use std::path::Path;

use plumb_core::plugin::{JsonEdit, edit_json};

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
