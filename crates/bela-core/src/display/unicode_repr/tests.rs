use super::*;
#[test]
fn versioned_assignments_and_nonprintable_categories() {
    assert!(!is_printable('\u{2ebf0}', 12));
    assert!(is_printable('\u{2ebf0}', 13));
    assert!(!is_printable('\u{1ccd6}', 13));
    assert!(is_printable('\u{1ccd6}', 14));
    for minor in [12, 13, 14] {
        for c in [
            '\0',
            '\u{85}',
            '\u{a0}',
            '\u{ad}',
            '\u{200d}',
            '\u{2028}',
            '\u{e000}',
            '\u{10ffff}',
        ] {
            assert!(!is_printable(c, minor));
        }
        for c in [' ', 'a', '\u{301}', '漢', '🙂'] {
            assert!(is_printable(c, minor));
        }
    }
}
#[test]
fn generated_ranges_are_sorted_disjoint_and_bounded() {
    for ranges in [
        data::NONPRINTING_16,
        data::DISABLED_15,
        data::ENABLED_15,
        data::DISABLED_151,
        data::ENABLED_151,
    ] {
        assert!(ranges.iter().all(|&(lo, hi)| lo <= hi && hi < 0x110000));
        assert!(ranges.windows(2).all(|w| w[0].1 + 1 < w[1].0));
    }
}
