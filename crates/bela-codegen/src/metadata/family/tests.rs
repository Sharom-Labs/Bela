use super::*;

#[test]
fn token_class_payloads_match_the_frozen_head_ledger() {
    crate::test_support::install_subsystems();
    let ledger = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../bela-core/src/expr/compound_golden.txt"
    ));
    let entries: Vec<_> = ledger
        .lines()
        .filter(|s| s.starts_with("Codegen::"))
        .collect();
    assert_eq!(entries.len(), C::ALL.len());
    for (i, c) in C::ALL.iter().enumerate() {
        let mut parts = entries[i].split('\t');
        assert_eq!(parts.next().unwrap(), format!("Codegen::{c:?}"));
        let expected = u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
        assert_eq!(c.head().code(), expected);
        assert_eq!(c.head().legacy_index(), 97);
    }
    assert_eq!(C::MatrixSolve as u16, 73);
}
