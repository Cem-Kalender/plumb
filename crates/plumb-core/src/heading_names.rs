//! 008 US4 (spec FR-030; contracts/syntax.md "US4: heading titles"): the name an anchored
//! section carries with `[mentions] names = [{ headings = true }]`.

/// The title of a heading whose rendered text (003 text rules: emphasis joined, code spans and
/// link text as text, markers removed) is `heading`: whitespace runs collapsed to one space,
/// trimmed; when the heading is a counting `heading`-form definition of `defined_key`, that key
/// and then every leading character that is not a Unicode letter or digit removed. `None` when
/// nothing is left.
///
/// ```
/// use plumb_core::heading_names::title;
/// assert_eq!(title("8.2 Storage limits", Some("8.2")).as_deref(), Some("Storage limits"));
/// assert_eq!(title("8.2 Storage limits", None).as_deref(), Some("8.2 Storage limits"));
/// assert_eq!(title("ADR-12: Use one database", Some("ADR-12")).as_deref(), Some("Use one database"));
/// assert_eq!(title("ADR-12", Some("ADR-12")), None);
/// assert_eq!(title("  Retention \n periods ", None).as_deref(), Some("Retention periods"));
/// ```
pub fn title(heading: &str, defined_key: Option<&str>) -> Option<String> {
    let mut text = String::with_capacity(heading.len());
    for (i, w) in heading.split_whitespace().enumerate() {
        if i > 0 {
            text.push(' ');
        }
        text.push_str(w);
    }
    let rest = match defined_key {
        // The heading starts with the key (006/FR-031); its rendered text does too.
        Some(key) => match text.strip_prefix(key) {
            Some(after) => after.trim_start_matches(|c: char| !c.is_alphanumeric()),
            None => text.as_str(),
        },
        None => text.as_str(),
    };
    (!rest.is_empty()).then(|| rest.to_string())
}
