//! The view page (004 research R9, contracts/html.md "File structure"): the template with the
//! HTML-escaped title, the embedded fonts (base64 `woff2`), the style sheet, the data block and
//! the renderer. No byte depends on anything but the assets and the view data; `\n` line
//! endings throughout.

use plumb_core::view::ViewData;
use plumb_core::view::data::data_block;

const TEMPLATE: &str = include_str!("../assets/view/template.html");
const CSS: &str = include_str!("../assets/view/view.css");
const JS: &str = include_str!("../assets/view/view.js");
const INTER: &[u8] = include_bytes!("../assets/fonts/Inter-latin.woff2");
const SOURCE_SERIF: &[u8] = include_bytes!("../assets/fonts/SourceSerif4-latin.woff2");

/// Standard base64 (RFC 4648, with padding).
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// HTML text escaping for the `<title>` element.
fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The page for `data`. The template's placeholders (`{{name}}`) are filled in one pass over
/// the template, so text inserted from the data is never scanned for placeholders.
pub fn page(data: &ViewData) -> String {
    let fill = |name: &str| -> String {
        match name {
            "title" => escape_html(&data.title),
            "inter" => base64(INTER),
            "source-serif" => base64(SOURCE_SERIF),
            "css" => CSS.to_string(),
            "data" => data_block(data),
            "js" => JS.to_string(),
            other => panic!("unknown placeholder {other} in the view template"),
        }
    };
    let mut out = String::with_capacity(TEMPLATE.len() + CSS.len() + JS.len() + 240_000);
    let mut rest = TEMPLATE;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .expect("closed placeholder in the view template");
        out.push_str(&fill(&after[..end]));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        for (input, want) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), want, "{input}");
        }
        assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    }

    #[test]
    fn title_is_escaped() {
        assert_eq!(
            escape_html("a & <b> \"c\" 'd'"),
            "a &amp; &lt;b&gt; &quot;c&quot; &#39;d&#39;"
        );
    }

    #[test]
    fn assets_have_no_carriage_return_and_no_stray_placeholder() {
        for (name, text) in [("template", TEMPLATE), ("css", CSS), ("js", JS)] {
            assert!(!text.contains('\r'), "{name} has \\r");
        }
        assert!(!CSS.contains("{{") && !JS.contains("{{"));
        assert!(!JS.to_ascii_lowercase().contains("</script"));
        assert!(!JS.contains("<!--"));
    }
}
