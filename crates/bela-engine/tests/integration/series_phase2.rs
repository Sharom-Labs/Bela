//! Phase-2 prep cases; execution belongs to the combined build window.
use bela_core::{Compound, Context, Func, Node};

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

#[test]
fn kernel_construction_reaches_order_algorithms() {
    let c = context();
    let x = c.symbol("x");
    let x2 = c.pow_(&x, &c.int(2));
    let o = c.order_x(&x2, &x).unwrap();
    assert!(matches!(o.node(), Node::Compound(Compound::Order, _)));
    assert_eq!(c.add_(vec![o.clone(), x2]), o);
    assert_eq!(
        c.mul_(vec![x.clone(), o.clone()]),
        c.order_x(&c.pow_(&x, &c.int(3)), &x).unwrap()
    );
    assert_eq!(
        c.pow_(&o, &c.int(2)),
        c.order_x(&c.pow_(&x, &c.int(4)), &x).unwrap()
    );
    assert_eq!(c.get_o(&o), Some(o.clone()));
    assert_eq!(c.remove_o(&o), c.zero());
    assert_eq!(
        c.order_contains(&o, &c.pow_(&x, &c.int(3))).unwrap(),
        Some(true)
    );
}

#[test]
fn leading_series_and_limit_dispatch_keep_the_same_results() {
    let c = context();
    let x = c.symbol("x");
    let sin = c.func_(Func::Sin, vec![x.clone()]);
    assert_eq!(
        c.limit(&c.div_(&sin, &x), &x, &c.zero(), "+").unwrap(),
        c.one()
    );
    assert_eq!(
        c.leadterm(&sin, &x, None, &c.one()).unwrap(),
        (c.one(), c.one())
    );
    let exp = c.func_(Func::Exp, vec![x.clone()]);
    let got = c
        .series(&exp, Some(&x), &c.zero(), 3, "+", None, &c.zero())
        .unwrap();
    let expected = c.add_(vec![
        c.one(),
        x.clone(),
        c.div_(&c.pow_(&x, &c.int(2)), &c.int(2)),
    ]);
    assert_eq!(c.remove_o(&got), expected);
    assert_eq!(
        c.get_o(&got),
        Some(c.order_x(&c.pow_(&x, &c.int(3)), &x).unwrap())
    );
}

#[test]
fn lazy_terms_survive_cache_clearing_between_yields() {
    let c = context();
    let x = c.symbol("x");
    let exp = c.func_(Func::Exp, vec![x.clone()]);
    let mut terms = c
        .lseries(&exp, Some(&x), &c.zero(), "+", None, &c.zero())
        .unwrap();
    assert_eq!(terms.next_term().unwrap(), Some(c.one()));
    bela_core::series::clear_cache();
    assert_eq!(terms.next_term().unwrap(), Some(x.clone()));
    bela_core::ext::lifecycle::clear_thread_memos();
    assert_eq!(
        terms.next_term().unwrap(),
        Some(c.div_(&c.pow_(&x, &c.int(2)), &c.int(2)))
    );
    assert_eq!(
        c.residue(&c.div_(&c.one(), &x), &x, &c.zero()).unwrap(),
        c.one()
    );
}
