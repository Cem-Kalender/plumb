//! 012 FR-012 (research R4; data-model.md finding `quiet-name.unknown`): `[mentions]
//! quiet_names` entries that no item carries.

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::model::RelPath;
use crate::{Corpus, Parsed};

/// Each `[mentions] quiet_names` entry that no item carries under any name source's case rule
/// (`mentions::carried_values`: field values of the documents with a usable, unambiguous ID,
/// and the section titles 012 FR-010 lets carry a name), at `plumb.toml` on the line of the
/// `quiet_names` key, with the closest carried value as written (`hints::closest`). Entries
/// come in file order.
pub fn check_quiet(corpus: &Corpus, parsed: &Parsed, out: &mut Vec<Pending>) {
    let m = &corpus.schema.mentions;
    if m.quiet_names.is_empty() {
        return;
    }
    let Ok(toml) = RelPath::new(crate::SCHEMA_FILE) else {
        return;
    };
    let carried = crate::mentions::carried_values(corpus, parsed);
    for entry in &m.quiet_names {
        if crate::mentions::quiet_entry_known(entry, &carried) {
            continue;
        }
        let f = Issue::new(
            RuleCode::QuietNameUnknown,
            m.quiet_names_line,
            entry.as_str(),
            format!("quiet name `{entry}` is carried by no item"),
            "name a value a `[mentions] names` source carries, or remove the entry",
        )
        .at(&toml);
        let hint = crate::hints::closest(entry, carried.iter().map(|(v, _)| v.as_str()));
        out.push(match hint {
            Some(h) => Pending::new(f, super::Hint::Exact(h)),
            None => Pending::plain(f),
        });
    }
}
