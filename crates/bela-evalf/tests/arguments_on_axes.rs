//! Its own process: the zero test is registered once.
use std::sync::atomic::{AtomicUsize, Ordering};

use bela_core::ext::certified_sign::register_zero;
use bela_core::{Context, EvalfOptions, Expr, Func, take_pending_error};

static ASKED: AtomicUsize = AtomicUsize::new(0);

/// The numbers below are zero, and so are both of their parts.
fn count(_: &Expr) -> Result<Option<bool>, ()> {
    let asked = ASKED.fetch_add(1, Ordering::Relaxed);
    assert!(asked < 50, "the question was asked of its own answer");
    Ok(Some(true))
}

/// The real part of an argument proved real has no digits either when it is
/// zero, which must not start another proof, about that part.
#[test]
fn the_axis_of_a_vanishing_argument_is_proved_once() {
    register_zero(count);
    bela_evalf::install();
    let c = Context::new();
    let root = |n: Expr| c.pow(&n, &c.rational(1, 2).unwrap()).unwrap();
    // sqrt(5 + 2*sqrt(6)) = sqrt(2) + sqrt(3)
    let twice = c.mul([c.int(2), root(c.int(6))]).unwrap();
    let nested = root(c.add([c.int(5), twice]).unwrap());
    let minus = |n| c.neg(&root(c.int(n))).unwrap();
    let zero = c.add([nested, minus(2), minus(3)]).unwrap();
    let value = c.func_unevaluated(Func::Gamma, &[zero]).unwrap();
    // A pole has no value.
    let shown = c.evalf(&value, 15, &EvalfOptions::default()).unwrap();
    assert_eq!(shown, value);
    let _ = take_pending_error();
    // Once for the axis, and once for whether it is zero.
    assert!(ASKED.load(Ordering::Relaxed) <= 2);
}
