//! `clear_memos` (SymPy's `clear_cache`) empties the solvers' memos through
//! the kernel's lifecycle hook.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::{Context, Expr};

/// `clear_memos` also frees what the `simplify`, polynomial (generator
/// order and construction) and `solve` memos hold.
#[test]
fn clear_memos_frees_solver_memo_nodes() {
    crate::test_support::install_subsystems();
    use crate::solve::{SolveFlags, SolveOutput};
    super::install();
    let c = Context::new();
    let before = c.len();
    // x**2*sqrt(y) - y: generators x and sqrt(y). (The symbols aren't
    // held: other caches keep what is built from a live symbol.)
    let x = c.symbol("memo_solving_x");
    let y = c.symbol("memo_solving_y");
    let r = c.sqrt(&y).unwrap();
    let e = c.add_(vec![
        c.mul_(vec![c.pow_(&x, &c.int(2)), r.clone()]),
        c.mul_(vec![c.int(-1), y.clone()]),
    ]);
    let p = c.poly_new(&e, &[], None).unwrap();
    let s = c.simplify(&e, Default::default()).unwrap();
    let sol = c.solve(
        vec![e.clone()],
        true,
        vec![x.clone()],
        false,
        SolveFlags::default(),
    );
    let SolveOutput::Exprs(v) = sol.unwrap() else {
        panic!("solve returns a list")
    };
    assert_eq!(v.len(), 2);
    let mut weak: Vec<_> = [&e, &p.gens[1], &s, &x, &y].map(Expr::downgrade).into();
    weak.extend(v.iter().map(Expr::downgrade));
    drop((x, y, r, e, p, s, v));
    // The memos keep the expressions (and their answers) alive...
    assert!(weak.iter().all(|w| w.upgrade().is_some()));
    crate::build::clear_memos();
    // ...until they are emptied.
    assert!(weak.iter().all(|w| w.upgrade().is_none()));
    assert!(c.len() <= before);
}
