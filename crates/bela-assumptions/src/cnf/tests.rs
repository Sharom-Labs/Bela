use super::Cnf;

#[test]
fn truth_constants_and_empty_clause_identities() {
    crate::test_support::install_subsystems();
    let t = Cnf::default();
    let f = Cnf::false_value();
    assert_eq!(Cnf::all_and(&[]), t);
    assert_eq!(Cnf::all_or(&[]), f);
    assert_eq!(t.negate(), f);
    assert_eq!(f.negate(), t);
    assert_eq!(Cnf::all_and(&[t.clone(), f.clone()]), f);
    assert_eq!(Cnf::all_or(&[f, t.clone()]), t);
}
