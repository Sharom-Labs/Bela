//! Full owner evaluation used by the pole-equality regression.
use bela_core::assume::Fact;
use bela_core::{Context, Func};
#[test]
fn numeric_pole_equality_remains_unevaluated() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.dummy(Some("C"), &[(Fact::Complex, true)], None).unwrap();
    let beta = c.func_(Func::Beta, vec![c.int(-1), c.int(-1)]);
    let base = c.sub_(&c.int(-1), &beta);
    let square = c.pow_(&base, &c.int(2));
    let root = c.pow_(&x, &c.div_(&c.one(), &c.int(2)));
    let f = c.sub_(&root, &square);
    let _candidate = c.add_(vec![
        c.one(),
        c.pow_(&beta, &c.int(4)),
        c.mul_(vec![c.int(4), c.pow_(&beta, &c.int(3))]),
        c.mul_(vec![c.int(4), beta.clone()]),
        c.mul_(vec![c.int(6), c.pow_(&beta, &c.int(2))]),
    ]);
    assert!(bela_core::take_pending_error().is_none());
    let eq = c
        .relational(bela_core::Compound::Equality, &f, &c.zero())
        .unwrap();
    let pending = bela_core::take_pending_error();
    assert!(pending.is_none(), "{pending:?}");
    assert!(matches!(
        eq.node(),
        bela_core::Node::Compound(bela_core::Compound::Equality, _)
    ));
}
