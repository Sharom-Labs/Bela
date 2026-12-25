//! A bounded search for counterexamples to equality and constancy. Unlike
//! `Expr._random`, none of these substitutions relax the symbol's domain.
use bela_ball_eval::{Ball, ComplexBall, proves_complex_unequal};

use crate::assume::ask;
use crate::expr::{Expr, Node};
#[allow(unused_imports)]
use crate::prelude::*;

const POINTS: [(i64, i64); 9] = [
    (0, 0),
    (-1, 0),
    (0, 1),
    (1, 0),
    (2, 0),
    (-2, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
];

fn admissible_points(c: &crate::Context, symbols: &[Expr]) -> Vec<Vec<(Expr, ComplexBall)>> {
    if symbols.len() > 8 || symbols.iter().any(|s| !matches!(s.node(), Node::Symbol(_))) {
        return vec![];
    }
    POINTS
        .into_iter()
        .filter_map(|(re, im)| {
            let value = if im == 0 {
                c.int(re)
            } else {
                c.add_(vec![c.int(re), c.mul_(vec![c.int(im), c.imaginary_unit()])])
            };
            let admissible = |s: &Expr| match s.node() {
                Node::Symbol(symbol) => symbol
                    .assumptions()
                    .iter()
                    .all(|&(fact, expected)| ask(&value, fact) == Some(expected)),
                _ => false,
            };
            if !symbols.iter().all(admissible) {
                return None;
            }
            let point = ComplexBall {
                re: Ball::integer(re).ok()?,
                im: Ball::integer(im).ok()?,
            };
            Some(symbols.iter().map(|s| (s.clone(), point.clone())).collect())
        })
        .collect()
}

pub(super) fn unequal(c: &crate::Context, a: &Expr, b: &Expr) -> bool {
    let mut free = c.free_symbols(a);
    free.extend(c.free_symbols(b));
    if free.is_empty() {
        return proves_complex_unequal(a, &[], b, &[]);
    }
    let symbols: Vec<_> = free.into_iter().collect();
    admissible_points(c, &symbols)
        .iter()
        .any(|at| proves_complex_unequal(a, at, b, at))
}

pub(super) fn varies(c: &crate::Context, e: &Expr, wrt: &[Expr]) -> bool {
    let symbols: Vec<_> = c.free_symbols(e).into_iter().collect();
    // A comparison must not change the value of a parameter outside `wrt`.
    if symbols.is_empty() || (!wrt.is_empty() && !symbols.iter().all(|s| wrt.contains(s))) {
        return false;
    }
    admissible_points(c, &symbols)
        .windows(2)
        .any(|at| proves_complex_unequal(e, &at[0], e, &at[1]))
}
