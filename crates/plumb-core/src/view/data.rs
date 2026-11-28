//! The page's data block (004 research R5, contracts/html.md "Safety"): the view data as
//! compact JSON, keys in data-model.md order, with every `<`, `>` and `&` written as the JSON
//! escapes `\u003c`, `\u003e` and `\u0026`. The block sits in
//! `<script type="application/json">`, whose raw text only `</script` can end; with no `<` in
//! the output, no document text can end it or open anything else. The JSON stays valid and
//! parses back to the same value (the three characters occur only inside strings).

use super::ViewData;

/// The data block's text (without the surrounding `<script>` element).
pub fn data_block(data: &ViewData) -> String {
    let json = serde_json::to_string(data).expect("view data serializes");
    let mut out = String::with_capacity(json.len() + json.len() / 16);
    for c in json.chars() {
        match c {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{Hidden, NotShown, ViewDoc, ViewGroup};

    fn sample(title: &str, label: &str) -> ViewData {
        ViewData {
            v: 1,
            title: title.to_string(),
            grouping: vec!["dir".into()],
            text: true,
            hidden: Hidden::default(),
            not_shown: NotShown::default(),
            unread: 0,
            groups: vec![ViewGroup {
                key: "dir".into(),
                name: "a&b <c>".into(),
                explicit: false,
                x: 1.5,
                y: -2.0,
                r: 10.1,
                members: vec![0],
                top: None,
            }],
            docs: vec![ViewDoc {
                id: "doc-a".into(),
                label: label.to_string(),
                doc_type: None,
                path: "a&b <c>/x.md".into(),
                group: 0,
                incoming: 0,
                x: 1.5,
                y: -2.0,
                r: 2.0,
                fields: vec![(
                    "title".into(),
                    crate::export::FieldValue::One(label.to_string()),
                )],
                body: None,
            }],
            links: vec![],
            group_links: vec![],
        }
    }

    #[test]
    fn no_angle_bracket_or_ampersand_and_round_trip() {
        let hostile = "</script><script>window.__pwned=1</script> & <!-- x --> \"q\" '";
        let d = sample(hostile, "<img src=x onerror=\"window.__pwned=1\">");
        let block = data_block(&d);
        assert!(!block.contains('<'), "{block}");
        assert!(!block.contains('>'));
        assert!(!block.contains('&'));
        assert!(!block.to_ascii_lowercase().contains("</script"));
        assert!(block.contains("\\u003c/script\\u003e"));
        // Parses back to the same value as the plain serialization.
        let back: serde_json::Value = serde_json::from_str(&block).unwrap();
        assert_eq!(back, serde_json::to_value(&d).unwrap());
        assert_eq!(back["title"], hostile);
    }

    #[test]
    fn keys_in_data_model_order() {
        let block = data_block(&sample("T", "L"));
        let at = |k: &str| block.find(&format!("\"{k}\":")).unwrap();
        let keys = [
            "v",
            "title",
            "grouping",
            "text",
            "hidden",
            "not_shown",
            "unread",
            "groups",
            "docs",
            "links",
            "group_links",
        ];
        for w in keys.windows(2) {
            assert!(at(w[0]) < at(w[1]), "{} before {}", w[0], w[1]);
        }
        assert!(block.starts_with("{\"v\":1,\"title\":\"T\","), "{block}");
        // Compact: no whitespace between tokens.
        assert!(!block.contains(": ") && !block.contains(", "));
    }
}
