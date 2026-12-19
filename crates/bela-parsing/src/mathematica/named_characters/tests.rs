use super::*;

#[test]
fn escape_grammar_and_exact_error_priority() {
    crate::test_support::install_subsystems();
    assert!(matches!(
        named_characters_to_unicode("α+x").unwrap(),
        Cow::Borrowed(_)
    ));
    assert_eq!(
        named_characters_to_unicode(r"a\[Beta]y\[LongEqual]z").unwrap(),
        "aβy==z"
    );
    assert_eq!(
        named_characters_to_unicode(r#""\[Alpha]" (* \[Beta] *)"#).unwrap(),
        "\"α\" (* β *)"
    );
    assert!(matches!(
        named_characters_to_unicode(r"\[ bad \[Unknown]"),
        Err(Fail::Value(_))
    ));
    assert!(
        matches!(named_characters_to_unicode(r"\[Alpha]\[bad1]"), Err(Fail::Syntax(s)) if s == "Unmatched '\\[' in 'α\\[bad1]'")
    );
    assert!(
        NAMED_CHARACTERS
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0)
    );
    for &(name, value) in NAMED_CHARACTERS {
        // All data entries pass through the actual replacement algorithm.
        let code = format!("\\[{name}]");
        let result = named_characters_to_unicode(&code);
        if value.contains(r"\[") {
            assert!(matches!(result, Err(Fail::Syntax(_))));
        } else {
            assert_eq!(result.unwrap(), value);
        }
    }
}
