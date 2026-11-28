//! The view page (004 research R9, contracts/html.md "File structure"): the template with the
//! HTML-escaped title, the embedded fonts (base64 `woff2`), the style sheet, the data block and
//! the renderer, and a Content-Security-Policy that allows exactly that renderer (its SHA-256
//! hash). No byte depends on anything but the assets and the view data; `\n` line endings
//! throughout.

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

/// SHA-256 (FIPS 180-4) of `bytes`: the hash of the inline renderer in the page's
/// Content-Security-Policy (`script-src 'sha256-…'`).
fn sha256(bytes: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = bytes.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((bytes.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

/// The text of the page's inline `<script>` element: the renderer after a line break (as the
/// template places it). The Content-Security-Policy allows exactly this text.
fn script_text() -> String {
    format!("\n{JS}")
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
            "script" => script_text(),
            "script-hash" => base64(&sha256(script_text().as_bytes())),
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

    /// FIPS 180-4 / NIST example vectors (one, two and many blocks), written by hand.
    #[test]
    fn sha256_matches_nist_vectors() {
        let hex = |d: [u8; 32]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(sha256(&vec![b'a'; 1_000_000])),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    /// The policy names the hash of the one inline script the page runs, and the script in the
    /// assembled page is exactly the hashed text; nothing else is allowed (no
    /// `'unsafe-inline'` for scripts, so event-handler attributes never run).
    #[test]
    fn csp_allows_exactly_the_inline_renderer() {
        let data = plumb_core::view::build(
            &plumb_core::Corpus::new(
                plumb_core::schema::parse_schema(
                    &std::fs::read_to_string(
                        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../../tests/fixtures/invoicing/plumb.toml"),
                    )
                    .unwrap(),
                )
                .unwrap(),
            ),
            &plumb_core::view::ViewInput { text: true },
        )
        .data;
        let p = page(&data);
        let csp_start = p
            .find("<meta http-equiv=\"Content-Security-Policy\" content=\"")
            .unwrap();
        let csp = &p[csp_start..p[csp_start..].find('>').unwrap() + csp_start];
        let hash = base64(&sha256(script_text().as_bytes()));
        assert!(
            csp.contains(&format!("script-src 'sha256-{hash}';")),
            "{csp}"
        );
        assert!(!csp.contains("script-src 'unsafe-inline'"), "{csp}");
        let open = "<script>";
        let start = p.find(open).unwrap() + open.len();
        let end = start + p[start..].find("</script>").unwrap();
        assert_eq!(&p[start..end], script_text());
        assert_eq!(p.matches(open).count(), 1);
    }
}
