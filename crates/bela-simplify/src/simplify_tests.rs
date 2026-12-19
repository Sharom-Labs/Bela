//! `simplify` with a quantity simplifier installed (as the Python host
//! always does) remembers the runs that never call it.
#[allow(unused_imports)]
use crate::prelude::*;
use std::rc::Rc;

use super::{SimplifyOpts, with_quantity_simplifier};
use crate::Func;
use crate::assume::Fact;
use crate::expr::{Context, Expr};

/// `floor((e + 1)/2) + 1`, nested `depth` times around a positive integer.
fn nested_floors(c: &Context, depth: usize) -> Expr {
    let mut e = c
        .symbol_with(
            "simplify_nested_floor_x",
            &[(Fact::Integer, true), (Fact::Positive, true)],
        )
        .unwrap();
    for _ in 0..depth {
        let half = c.div_(&c.add_(vec![e, c.int(1)]), &c.int(2));
        e = c.add_(vec![c.func_(Func::Floor, vec![half]), c.int(1)]);
    }
    e
}

/// `simplify` runs (memo misses) for `nested_floors(depth)` from empty
/// memos, with an identity quantity simplifier installed; and its answer.
fn runs(c: &Context, depth: usize) -> (u64, Expr) {
    crate::install();
    let e = nested_floors(c, depth);
    crate::build::clear_memos();
    let before = super::SIMPLIFY_RUNS.get();
    let r = with_quantity_simplifier(Rc::new(|e: &Expr| e.clone()), || {
        c.simplify(&e, SimplifyOpts::default())
    })
    .unwrap();
    (super::SIMPLIFY_RUNS.get() - before, r)
}

/// The deep step simplifies every function's arguments, and each of those
/// simplifications repeats the step on its own argument: without the memo,
/// each nesting level doubles the work (2**depth runs).
#[test]
fn nested_function_arguments_are_simplified_once() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (r6, _) = runs(&c, 6);
    let (r12, s12) = runs(&c, 12);
    eprintln!("simplify runs: {r6} at depth 6, {r12} at depth 12");
    assert!(
        r12 <= 3 * r6,
        "simplify runs grow exponentially: {r6} at depth 6, {r12} at depth 12"
    );
    // The same answer as without a quantity simplifier.
    crate::build::clear_memos();
    assert_eq!(
        c.simplify(&nested_floors(&c, 12), SimplifyOpts::default())
            .unwrap(),
        s12
    );
}

/// Random sums and products over a few shared sums, with negative
/// coefficients: subexpressions occur many times.
fn shared_exprs(c: &Context) -> Vec<Expr> {
    let syms: Vec<Expr> = ["shared_walk_a", "shared_walk_b", "shared_walk_c"]
        .iter()
        .map(|s| c.symbol(s))
        .collect();
    let mut state = 77_u64;
    let mut next = |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    let mut pool = syms.clone();
    for _ in 0..40 {
        let a = pool[next(pool.len() as u64) as usize].clone();
        let b = pool[next(pool.len() as u64) as usize].clone();
        let k = c.int(next(7) as i64 - 3);
        let e = match next(3) {
            0 => c.add_(vec![a, c.mul_(vec![k, b])]),
            1 => c.mul_(vec![k, a, b]),
            _ => c.add_(vec![c.mul_(vec![c.int(-1), a]), b, k]),
        };
        pool.push(e);
    }
    pool
}

/// The memoized bottom-up walks (each subexpression walked once) give
/// the tree walks' answers.
#[test]
fn pure_bottom_up_walks_match_the_tree_walks() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let renorm = |x: &Expr| -> crate::Result<Option<Expr>> {
        if matches!(x.node(), crate::expr::Node::Mul(_)) && !c.neg_neg_is_self(x) {
            let nn = c.neg_(&c.neg_(x));
            if nn != *x {
                return Ok(Some(nn));
            }
        }
        Ok(None)
    };
    let flip = |x: &Expr| -> crate::Result<Expr> {
        Ok(match x.node() {
            crate::expr::Node::Add(_) => c.neg_(x),
            _ => x.clone(),
        })
    };
    for e in shared_exprs(&c) {
        let tree = c.replace_bottom_up(&e, &mut |x| renorm(x)).unwrap();
        let dag = c.replace_bottom_up_pure(&e, &mut |x| renorm(x)).unwrap();
        assert_eq!(tree, dag);
        let tree = c.bu(&e, &mut |x| flip(x)).unwrap();
        let dag = c.bu_pure(&e, &mut |x| flip(x)).unwrap();
        assert_eq!(tree, dag);
    }
}
