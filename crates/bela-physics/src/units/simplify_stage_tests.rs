//! The kernel's simplify stage for quantities (`ext::flags::SIMPLIFY_STAGE`),
//! with a real `Quantity` (moved from the kernel's simplify tests).
use std::cell::Cell;
use std::rc::Rc;

use bela_core::build::simplify_settings::SimplifyOpts;
use bela_core::{Context, Expr, Func};
use bela_simplify::settings::with_quantity_simplifier;

use crate::prelude::*;

/// A run that called the quantity simplifier isn't remembered: the next
/// one calls it again.
#[test]
fn runs_calling_the_quantity_simplifier_are_not_remembered() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let name = c.symbol("simplify_memo_meter");
    let q = c
        .unit_quantity(false, &name, &name, [None; 4], false)
        .unwrap();
    let x = c.symbol("simplify_memo_x");
    let e = c.func_(Func::Floor, vec![c.mul_(vec![q, x])]);
    let calls = Rc::new(Cell::new(0));
    bela_core::clear_memos();
    for expected in 1..=2 {
        let n = calls.clone();
        with_quantity_simplifier(
            Rc::new(move |e: &Expr| {
                n.set(n.get() + 1);
                e.clone()
            }),
            || c.simplify(&e, SimplifyOpts::default()),
        )
        .unwrap();
        assert!(
            calls.get() >= expected,
            "the quantity simplifier was skipped"
        );
    }
}
