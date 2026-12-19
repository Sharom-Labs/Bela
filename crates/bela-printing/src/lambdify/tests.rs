use super::*;
use crate::Context;

#[test]
fn identifiers() {
    crate::test_support::install_subsystems();
    assert!(is_safe_ident("x_1"));
    assert!(!is_safe_ident("lambda"));
    assert!(!is_safe_ident("1x"));
    assert!(!is_safe_ident("x y"));
}

#[test]
fn unique_names() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let e = c.add([c.symbol("_d"), c.symbol("d")]).unwrap();
    assert_eq!(unique_name("d", &e), "__d");
}
