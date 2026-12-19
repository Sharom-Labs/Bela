use super::count;
use crate::generate::lehmer;

#[test]
fn extended_count_matches_independent_lehmer_at_segment_and_root_edges() {
    for n in [
        10_000,
        31_337,
        100_000,
        999_999,
        1_000_000,
        1_000_001,
        11_313_791,
        134_217_727,
        134_217_728,
        134_217_729,
    ] {
        assert_eq!(count(n), lehmer::count(n), "pi({n})");
    }
}
