//! Facade-linked tests: the real N12 extension owns these callbacks.
use bela_native_base::{Ctx, NativeHost, Op, Value};
use bela_native_calculus::ops::calculus;

#[test]
fn compatibility_counts_use_the_owner_and_preserve_context() {
    for _ in 0..2 {
        let core = bela_core::Context::new();
        let host = NativeHost;
        let ctx = Ctx::new(&core, &host);
        let x = core.symbol("x");
        let variables = vec![Value::Expr(x.clone()), Value::int(3)];
        let direct = calculus::variable_counts(&ctx, &variables).unwrap();
        let bridged =
            bela_native_base::derivative_policy::variable_counts(&ctx, &variables).unwrap();
        assert_eq!(direct, bridged);
        assert_eq!(direct, vec![(x, core.integer(3))]);
        assert!(core.owns(&direct[0].0));
        assert!(core.owns(&direct[0].1));
    }
}

#[test]
fn entry_planner_uses_the_actual_descriptor_and_declines_keywords() {
    let core = bela_core::Context::new();
    let host = NativeHost;
    let ctx = Ctx::new(&core, &host);
    let descriptor: &'static Op =
        bela_native_base::find("Expr.diff").expect("registered owner descriptor");
    assert!(std::ptr::eq(descriptor, &calculus::EXPR_DIFF));
    let planner = bela_native_base::registry::entry_planner(descriptor).unwrap();
    assert!(std::ptr::eq((planner.operation)(), descriptor));
    let x = core.symbol("x");
    let out = (planner.run)(
        &ctx,
        &[x.clone()],
        &[Value::Expr(x)],
        &[("simplify", Value::Bool(false))],
    )
    .unwrap();
    assert!(out.is_none());
}
