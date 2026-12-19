//! Structural expression helpers must not require the series subsystem.
use bela_core::{Context, Func, Node};

#[test]
fn shared_expression_operations_work_without_installation() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let p = c.add_(vec![x.clone(), c.int(2)]);
    assert_eq!(c.subs1(&p, &x, &y).unwrap(), c.add_(vec![y, c.int(2)]));
    assert!(c.has_free(&p, &x));
    assert_eq!(c.free_symbols_sorted(&p), vec![x.clone()]);
    assert_eq!(
        c.as_independent(&p, std::slice::from_ref(&x), Some(true)),
        (c.int(2), x.clone())
    );
    assert!(c.is_polynomial(&p, &x));
    assert!(!c.is_polynomial(&c.func_(Func::Sin, vec![x.clone()]), &x));
    assert_eq!(c.remove_o(&p), p);
    assert_eq!(c.get_o(&p), None);
    assert!(matches!(
        c.new_dummy(Some("x"), &[]).node(),
        Node::Symbol(_)
    ));
}
