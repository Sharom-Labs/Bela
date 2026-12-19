//! The ODE memo participates in the existing kernel lifecycle.

use crate::expr::{Context, Expr};

/// `clear_memos` frees the ODEs `nth_algebraic`'s memo holds.
#[test]
fn clear_memos_frees_nth_algebraic_matches() {
    crate::test_support::install_subsystems();
    use crate::ode::dsolve::{OdeOpts, classify_ode};
    super::install();
    let c = Context::new();
    let before = c.len();
    let x = c.symbol("memo_ode_x");
    let f = crate::function::FunctionHead::undefined("memo_ode_f", &[]).unwrap();
    let fx = c.apply(&f, std::slice::from_ref(&x)).unwrap();
    // f(x)' - f(x)**2*x: nth_algebraic finds no Dummy-free solution
    let d = c
        .derivative_(&fx, vec![(x.clone(), c.one())], true)
        .unwrap();
    let e = c.add_(vec![
        d,
        c.mul_(vec![c.int(-1), x.clone(), c.pow_(&fx, &c.int(2))]),
    ]);
    let opts = OdeOpts {
        hint: "nth_algebraic".into(),
        ..OdeOpts::default()
    };
    classify_ode(&c, &e, Some(&fx), true, &opts, false).unwrap();
    let weak: Vec<_> = [&e, &fx, &x].map(Expr::downgrade).into();
    drop((x, f, fx, e));
    assert!(weak.iter().all(|w| w.upgrade().is_some()));
    crate::build::clear_memos();
    assert!(weak.iter().all(|w| w.upgrade().is_none()));
    assert!(c.len() <= before);
}
