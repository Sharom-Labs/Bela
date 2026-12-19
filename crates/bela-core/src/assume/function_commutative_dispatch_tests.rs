use super::*;

#[test]
fn seeding_function_keeps_commutativity_lazy() {
    let c = crate::Context::new();
    let x = c.symbol("lazy_commutative_x");
    let e = c.func(crate::Func::Sin, &[x]).unwrap();
    let kb = Kb(e.fact_cell());
    kb.seed(&e);
    assert!(get(kb.load(), Fact::Commutative).is_none());
    assert_eq!(ask(&e, Fact::Commutative), Some(true));
    assert_eq!(get(kb.load(), Fact::Commutative), Some(Some(true)));
}
