use super::*;
use crate::expr::Context;
use crate::rootof::poly_of;

#[test]
fn metadata_does_not_keep_root_expressions_alive() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let key: Key = [1, 0, -1, -1].into_iter().map(BigInt::from).collect();
    let poly = poly_of(&key, &c.symbol("x"));
    let root = c.crootof_raw(&poly, 0);
    let weak = root.downgrade();
    set_root_key(&root, &key, 0);
    // Metadata owns only coefficient integers and a weak handle, never
    // the expression, generator or Context.
    drop(root);
    assert!(!weak.is_alive());
}
