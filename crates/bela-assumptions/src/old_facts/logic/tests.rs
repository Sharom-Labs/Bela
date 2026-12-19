use super::*;

fn a(s: &str) -> Logic {
    Logic::atom(s)
}

#[test]
fn canonical_forms() {
    crate::test_support::install_subsystems();
    assert_eq!(Logic::and(vec![a("a"), a("a").not()]), Logic::Bool(false));
    assert_eq!(Logic::or(vec![a("a"), a("a").not()]), Logic::Bool(true));
    assert_eq!(Logic::and(vec![a("a")]), a("a"));
    assert_eq!(
        Logic::and(vec![a("b"), Logic::and(vec![a("a"), a("c")])]),
        Logic::And(vec![a("a"), a("b"), a("c")])
    );
    assert_eq!(
        Logic::and(vec![a("a"), a("b")]).not(),
        Logic::Or(vec![a("a").not(), a("b").not()])
    );
}

#[test]
fn fromstring() {
    crate::test_support::install_subsystems();
    assert_eq!(
        Logic::fromstring("!a & b | c").unwrap(),
        Logic::Or(vec![Logic::And(vec![a("a").not(), a("b")]), a("c")])
    );
    assert!(Logic::fromstring("a&b").is_err());
    assert!(Logic::fromstring("& a").is_err());
    assert!(Logic::fromstring("a b").is_err());
    assert!(Logic::fromstring("a &").is_err());
    assert!(Logic::fromstring("! a").is_err());
}
