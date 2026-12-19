//! Prep regressions for the integration suite; not run in no-build prep.
use bela_core::Context;

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

#[test]
fn installed_boolean_minimization_is_reached_through_the_kernel_service() {
    let c = context();
    let a = c.symbol("a");
    let b = c.symbol("b");
    let ab = c.and_or(false, vec![a.clone(), b.clone()]).unwrap();
    let anb = c
        .and_or(false, vec![a.clone(), c.not(&b).unwrap()])
        .unwrap();
    let input = c.and_or(true, vec![ab, anb]).unwrap();
    assert_eq!(
        c.simplify_logic(&input, Some(true), true, false, None)
            .unwrap(),
        a
    );
}
