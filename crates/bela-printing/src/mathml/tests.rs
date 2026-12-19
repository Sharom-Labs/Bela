use super::{Xml, ascii_charrefs, to_html_mathml, to_mathml};
use crate::expr::Context;

#[test]
fn writes_as_minidom() {
    crate::test_support::install_subsystems();
    let x = Xml::el("mrow")
        .with(Xml::leaf("mi", "x"))
        .with(Xml::el("plus"))
        .with(
            Xml::el("mi")
                .attr("mathvariant", "bold")
                .with(Xml::text("&pi;")),
        );
    assert_eq!(
        x.to_xml(),
        "<mrow><mi>x</mi><plus/><mi mathvariant=\"bold\">&pi;</mi></mrow>"
    );
    assert_eq!(
        x.to_pretty_xml("\t", "\n"),
        "<mrow>\n\t<mi>x</mi>\n\t<plus/>\n\t<mi mathvariant=\"bold\">&pi;</mi>\n</mrow>\n"
    );
    assert_eq!(ascii_charrefs("\u{3c6}x"), "&#966;x");
}

#[test]
fn prints_sums() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("x");
    let e = c.add_(vec![x, c.one()]);
    assert_eq!(
        to_mathml(&e, false),
        "<apply><plus/><ci>x</ci><cn>1</cn></apply>"
    );
    assert_eq!(
        to_mathml(&e, true),
        "<mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow>"
    );
}

#[test]
fn html_mathml_escapes_operators_and_keeps_entities() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("x");
    let y = c.symbol("y");
    for k in [
        bela_core::Compound::StrictLessThan,
        bela_core::Compound::StrictGreaterThan,
    ] {
        let relation = c.relational(k, &x, &y).unwrap();
        let html = to_html_mathml(&relation);
        // Every '<' starts a tag, every '>' ends one: the text is well formed.
        let mut in_tag = false;
        for (i, ch) in html.char_indices() {
            match ch {
                '<' => {
                    assert!(!in_tag, "nested '<' in {html}");
                    assert!(
                        html[i + 1..].starts_with(|n: char| n.is_ascii_alphabetic() || n == '/')
                    );
                    in_tag = true;
                }
                '>' => {
                    assert!(in_tag, "bare '>' in {html}");
                    in_tag = false;
                }
                _ => (),
            }
        }
        assert!(html.contains("&lt;") || html.contains("&gt;"), "{html}");
    }
    let sum = c.add_(vec![x.clone(), c.pi()]);
    assert_eq!(to_html_mathml(&sum), to_mathml(&sum, true));
}
