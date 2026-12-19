//! Kernel-only S1 contract: missing required stages fail, never identity.
use bela_core::{Context, Error, Node, Special, take_pending_error};

fn missing(error: Error) {
    assert!(
        matches!(error, Error::Runtime(ref message) if message.contains("bela-simplify")),
        "{error:?}"
    );
}

#[test]
fn missing_simplify_is_explicit_and_general_helpers_remain_usable() {
    let c = Context::new();
    let x = c.symbol("x");
    assert_eq!(c.args_cnc_split(&x), (vec![x.clone()], vec![]));
    assert_eq!(c.as_content_primitive(&c.int(2), true), (c.int(2), c.one()));
    assert_eq!(
        c.linear_coeffs(&x, &[x.clone()]),
        Some(vec![c.one(), c.zero()])
    );
    missing(c.collect(&x, &[x.clone()], true, None).unwrap_err());
    missing(take_pending_error().unwrap());
    missing(c.equals(&x, &x).unwrap_err());
    missing(take_pending_error().unwrap());
    let log = c.logcombine(&x, false);
    assert!(matches!(log.node(), Node::Special(Special::NaN)));
    missing(take_pending_error().unwrap());
    let factor = c.factor_terms(&x, false, false, true);
    assert!(matches!(factor.node(), Node::Special(Special::NaN)));
    missing(take_pending_error().unwrap());
    let power = c.powsimp(
        &x,
        false,
        bela_core::build::power_options::Combine::All,
        false,
    );
    assert!(matches!(power.node(), Node::Special(Special::NaN)));
    missing(take_pending_error().unwrap());
    assert!(take_pending_error().is_none());
}
