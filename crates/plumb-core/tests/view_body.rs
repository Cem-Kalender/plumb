//! 004 T033: the body tree of the view (research R6; data-model.md `Block`, `Inline`).
//!
//! Every expected tree below is written by hand from the Markdown input and research R6:
//! headings of levels 1–6 mapped to 2–4 (the first level-1 heading omitted), paragraphs, nested
//! lists, emphasis, strong, inline code, code blocks as `Pre`, links and autolinks as their text,
//! images as their alt text, HTML comments (all plumb markers) removed, any other HTML kept as
//! literal text, a table as one paragraph per row with the cells joined by ` | `, block quotes
//! and rules as text. Soft breaks are spaces, hard breaks `Break`; adjacent text runs are one
//! `Text`; leading and trailing white space of a paragraph or heading is dropped, and a
//! paragraph left empty (only a comment) is dropped.

mod common;

use plumb_core::view::body::blocks;
use plumb_core::view::{Block, Inline};

fn t(s: &str) -> Inline {
    Inline::Text(s.to_string())
}
fn em(i: Vec<Inline>) -> Inline {
    Inline::Em(i)
}
fn strong(i: Vec<Inline>) -> Inline {
    Inline::Strong(i)
}
fn code(s: &str) -> Inline {
    Inline::Code(s.to_string())
}
fn p(inlines: Vec<Inline>) -> Block {
    Block::Para { inlines }
}
fn h(level: u8, inlines: Vec<Inline>) -> Block {
    Block::Heading { level, inlines }
}
fn ul(items: Vec<Vec<Block>>) -> Block {
    Block::List {
        ordered: false,
        start: None,
        items,
    }
}
fn ol(items: Vec<Vec<Block>>) -> Block {
    ol_from(1, items)
}
fn ol_from(start: u64, items: Vec<Vec<Block>>) -> Block {
    Block::List {
        ordered: true,
        start: Some(start),
        items,
    }
}
fn pre(s: &str) -> Block {
    Block::Pre {
        text: s.to_string(),
    }
}

#[test]
fn frontmatter_is_not_body() {
    let src = "---\nid: a\ntitle: A\n---\n\nText.\n";
    assert_eq!(blocks(src), vec![p(vec![t("Text.")])]);
}

#[test]
fn headings_map_to_levels_two_to_four_and_the_first_level_one_is_omitted() {
    let src =
        "# Title\n\n# Second\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n";
    assert_eq!(
        blocks(src),
        vec![
            h(2, vec![t("Second")]),
            h(2, vec![t("Two")]),
            h(3, vec![t("Three")]),
            h(4, vec![t("Four")]),
            h(4, vec![t("Five")]),
            h(4, vec![t("Six")]),
        ]
    );
}

#[test]
fn a_body_without_a_level_one_heading_keeps_its_headings() {
    assert_eq!(
        blocks("## Only\n\nx\n"),
        vec![h(2, vec![t("Only")]), p(vec![t("x")])]
    );
}

#[test]
fn heading_with_inline_formatting() {
    assert_eq!(
        blocks("# T\n\n## The `x` *rule*\n"),
        vec![h(
            2,
            vec![t("The "), code("x"), t(" "), em(vec![t("rule")])]
        )]
    );
}

#[test]
fn paragraphs_with_soft_and_hard_breaks() {
    // A soft break (plain line end) is a space; a hard break (two trailing spaces or a
    // backslash) is `Break`.
    let src = "one\ntwo  \nthree\\\nfour\n\nnext paragraph\n";
    assert_eq!(
        blocks(src),
        vec![
            p(vec![
                t("one two"),
                Inline::Break,
                t("three"),
                Inline::Break,
                t("four")
            ]),
            p(vec![t("next paragraph")]),
        ]
    );
}

#[test]
fn nested_lists_ordered_and_unordered() {
    let src = "- a\n- b\n  1. b1\n  2. b2\n     - deep\n- c\n";
    assert_eq!(
        blocks(src),
        vec![ul(vec![
            vec![p(vec![t("a")])],
            vec![
                p(vec![t("b")]),
                ol(vec![
                    vec![p(vec![t("b1")])],
                    vec![p(vec![t("b2")]), ul(vec![vec![p(vec![t("deep")])]])],
                ]),
            ],
            vec![p(vec![t("c")])],
        ])]
    );
}

#[test]
fn ordered_lists_keep_their_start_number() {
    // `3.` starts at 3, `0)` at 0, `1.` at 1; serialized with the start only when it is not 1.
    let src = "3. three\n4. four\n\ntext\n\n0) zero\n\ntext\n\n1. one\n";
    let b = blocks(src);
    assert_eq!(
        b,
        vec![
            ol_from(3, vec![vec![p(vec![t("three")])], vec![p(vec![t("four")])]]),
            p(vec![t("text")]),
            ol_from(0, vec![vec![p(vec![t("zero")])]]),
            p(vec![t("text")]),
            ol(vec![vec![p(vec![t("one")])]]),
        ]
    );
    assert_eq!(
        serde_json::to_string(&b).unwrap(),
        r#"[["ol",[[["p",[["t","three"]]]],[["p",[["t","four"]]]]],3],["p",[["t","text"]]],["ol",[[["p",[["t","zero"]]]]],0],["p",[["t","text"]]],["ol",[[["p",[["t","one"]]]]]]]"#
    );
}

#[test]
fn loose_list_items_hold_paragraphs() {
    let src = "1. first\n\n   more\n\n2. second\n";
    assert_eq!(
        blocks(src),
        vec![ol(vec![
            vec![p(vec![t("first")]), p(vec![t("more")])],
            vec![p(vec![t("second")])],
        ])]
    );
}

#[test]
fn emphasis_and_strong_nested() {
    let src = "a *b **c** d* e __f _g_ h__\n";
    assert_eq!(
        blocks(src),
        vec![p(vec![
            t("a "),
            em(vec![t("b "), strong(vec![t("c")]), t(" d")]),
            t(" e "),
            strong(vec![t("f "), em(vec![t("g")]), t(" h")]),
        ])]
    );
}

#[test]
fn inline_code() {
    assert_eq!(
        blocks("Use `plumb view` now.\n"),
        vec![p(vec![t("Use "), code("plumb view"), t(" now.")])]
    );
}

#[test]
fn fenced_and_indented_code_are_pre() {
    let src = "```rust\nfn main() {}\n<b>x</b>\n```\n\n    indented\n    code\n";
    assert_eq!(
        blocks(src),
        vec![pre("fn main() {}\n<b>x</b>"), pre("indented\ncode")]
    );
}

#[test]
fn links_images_and_autolinks_are_their_text() {
    let src = "See [the *rules*](rules/a.md), ![a chart](x.png) and <https://example.com/x>.\n";
    assert_eq!(
        blocks(src),
        vec![p(vec![
            t("See the "),
            em(vec![t("rules")]),
            t(", a chart and https://example.com/x."),
        ])]
    );
}

#[test]
fn javascript_links_keep_only_their_text() {
    let src = "[click](javascript:alert(1)) ![x](javascript:alert(2)) <javascript:alert(3)>\n";
    // The autolink's text is its destination as written: text, never a link.
    assert_eq!(blocks(src), vec![p(vec![t("click x javascript:alert(3)")])]);
}

#[test]
fn comments_and_plumb_markers_are_removed() {
    let src = "# T\n\n## Terms\n<!-- plumb:anchor terms -->\n<!-- plumb:requires reg-x#a -->\n\nPay <!-- plumb:mention def-x --> now.\n\n<!-- a plain comment -->\n\nEnd.\n";
    assert_eq!(
        blocks(src),
        vec![
            h(2, vec![t("Terms")]),
            p(vec![t("Pay  now.")]),
            p(vec![t("End.")]),
        ]
    );
}

#[test]
fn a_comment_spread_over_lines_inside_a_paragraph_is_removed() {
    let src = "Before <!-- a\nlong comment --> after.\n";
    assert_eq!(blocks(src), vec![p(vec![t("Before  after.")])]);
}

#[test]
fn inline_and_block_html_are_literal_text() {
    let src = "Click <b onclick=\"x()\">here</b>.\n\n<div class=\"note\">\n<script>window.__pwned=1</script>\n</div>\n";
    assert_eq!(
        blocks(src),
        vec![
            p(vec![t("Click <b onclick=\"x()\">here</b>.")]),
            p(vec![t(
                "<div class=\"note\">\n<script>window.__pwned=1</script>\n</div>"
            )]),
        ]
    );
}

#[test]
fn block_html_loses_its_comments_but_keeps_the_rest() {
    let src = "<div>\n<!-- hidden -->\nshown\n</div>\n";
    assert_eq!(blocks(src), vec![p(vec![t("<div>\n\nshown\n</div>")])]);
}

#[test]
fn entities_are_decoded_text() {
    assert_eq!(
        blocks("a &amp; b &lt;c&gt; \"q\" 'r'\n"),
        vec![p(vec![t("a & b <c> \"q\" 'r'")])]
    );
}

#[test]
fn a_table_is_one_paragraph_per_row() {
    let src = "| Term | Days |\n|------|-----:|\n| Net | **30** |\n| Grace | 14 |\n";
    assert_eq!(
        blocks(src),
        vec![
            p(vec![t("Term | Days")]),
            p(vec![t("Net | "), strong(vec![t("30")])]),
            p(vec![t("Grace | 14")]),
        ]
    );
}

#[test]
fn block_quotes_and_rules_are_text() {
    // A block quote's content is kept in place (no quote element); a rule is its source text.
    let src = "> Quoted *text*.\n>\n> - item\n\n***\n\nAfter.\n";
    assert_eq!(
        blocks(src),
        vec![
            p(vec![t("Quoted "), em(vec![t("text")]), t(".")]),
            ul(vec![vec![p(vec![t("item")])]]),
            p(vec![t("***")]),
            p(vec![t("After.")]),
        ]
    );
}

#[test]
fn an_empty_body_has_no_blocks() {
    assert_eq!(blocks("---\nid: a\n---\n"), Vec::<Block>::new());
    assert_eq!(blocks(""), Vec::<Block>::new());
}

/// The full tree of `tests/fixtures/invoicing/rules/payment-terms.md`, written by hand from the
/// file: the level-1 heading is omitted, the marker blocks under the headings are removed, the
/// line ends inside paragraphs are spaces.
#[test]
fn payment_terms_full_tree() {
    let src = include_str!("../../../tests/fixtures/invoicing/rules/payment-terms.md");
    let expected = vec![
        p(vec![t(
            "These terms apply to every invoice we issue to business customers.",
        )]),
        h(2, vec![t("Standard term")]),
        p(vec![t(
            "Customers pay each invoice within 30 days of the invoice date. The due date is printed on the invoice.",
        )]),
        h(2, vec![t("Grace period")]),
        p(vec![t(
            "Notwithstanding the due date determined in accordance with the standard term above, and without prejudice to the customer's obligation to pay by that date, no late-payment interest shall accrue in respect of any amount that remains unpaid after the due date until a period of 14 days, counted from the day following the due date, has elapsed, which period is, for the purposes of this policy, referred to as the grace period and shall not be construed as an extension of the payment term.",
        )]),
        h(2, vec![t("Exceptions")]),
        p(vec![t(
            "A different payment term may be agreed only in the signed customer contract and must be approved in writing by the finance lead. Agreed exceptions are recorded on the customer's account so that invoicing and dunning use the agreed term instead of the standard term.",
        )]),
    ];
    assert_eq!(blocks(src), expected);
}

/// `ViewDoc.body` is filled by `view::build` (and left out with `--no-text`): the invoicing
/// document `rule-payment-terms` carries the tree above.
#[test]
fn build_fills_the_body_and_no_text_leaves_it_out() {
    let corpus = common::load_fixture("invoicing");
    let src = include_str!("../../../tests/fixtures/invoicing/rules/payment-terms.md");
    let with = plumb_core::view::build(&corpus, &plumb_core::view::ViewInput { text: true });
    let doc = with
        .data
        .docs
        .iter()
        .find(|d| d.id == "rule-payment-terms")
        .unwrap();
    assert_eq!(doc.body.as_ref(), Some(&blocks(src)));
    assert!(with.data.docs.iter().all(|d| d.body.is_some()));
    let without = plumb_core::view::build(&corpus, &plumb_core::view::ViewInput { text: false });
    assert!(without.data.docs.iter().all(|d| d.body.is_none()));
}

/// Research R6: footnotes are kept as literal text. The reference stays `[^label]` in its
/// paragraph; the definition is its own paragraph starting `[^label]: `, its HTML literal, its
/// emphasis kept. A `[^x]` without a definition is plain text. A definition is not a link
/// reference: no destination is taken from it.
#[test]
fn footnotes_are_literal_text() {
    let src = "Text with a note[^1] and a lone [^x].\n\n[^1]: The *note* <b>x</b>.\n\nAfter.\n";
    assert_eq!(
        blocks(src),
        vec![
            p(vec![t("Text with a note[^1] and a lone [^x].")]),
            p(vec![t("[^1]: The "), em(vec![t("note")]), t(" <b>x</b>.")]),
            p(vec![t("After.")]),
        ]
    );
    // A definition that holds two paragraphs: the label goes before the first one only.
    let src = "See[^n].\n\n[^n]: First.\n\n    Second.\n";
    assert_eq!(
        blocks(src),
        vec![
            p(vec![t("See[^n].")]),
            p(vec![t("[^n]: First.")]),
            p(vec![t("Second.")]),
        ]
    );
}
