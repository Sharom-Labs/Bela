use super::*;

#[test]
fn empty_identities_and_invalid_negation() {
    crate::test_support::install_subsystems();
    assert!(compose("and", &[]).unwrap().clauses.is_empty());
    assert_eq!(compose("or", &[]).unwrap().clauses.len(), 1);
    assert!(compose("not", &[]).is_err());
    assert!(compose("unknown", &[]).is_err());
}
