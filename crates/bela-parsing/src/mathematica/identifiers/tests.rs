use super::*;

#[test]
fn xid_rules_are_not_alphabetic_or_numeric_approximations() {
    crate::test_support::install_subsystems();
    for version in [
        IdentifierVersion::Unicode14,
        IdentifierVersion::Unicode15,
        IdentifierVersion::Unicode15_1,
        IdentifierVersion::Unicode16,
        IdentifierVersion::Unicode17,
    ] {
        assert!(version.is_literal("$α\u{301}`x2"));
        assert!(!version.is_literal("\u{301}x"));
        assert!(!version.is_literal("a_"));
        assert!(!version.is_literal("a²"));
        assert!(!version.is_literal("a😀"));
        assert!(!version.is_literal("`x"));
    }
    // Kawi letters first appeared in Unicode 15.
    assert!(!IdentifierVersion::Unicode14.allows('\u{11f04}', true));
    assert!(IdentifierVersion::Unicode15.allows('\u{11f04}', true));
    // CJK extension I (15.1) and Todhri (16) were absent in Unicode 15.
    assert!(!IdentifierVersion::Unicode15.allows('\u{2ebf0}', true));
    assert!(IdentifierVersion::Unicode15_1.allows('\u{2ebf0}', true));
    assert!(!IdentifierVersion::Unicode15_1.allows('\u{105c0}', true));
    assert!(IdentifierVersion::Unicode16.allows('\u{105c0}', true));
}
