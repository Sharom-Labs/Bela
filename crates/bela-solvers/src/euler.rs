//! `sympy/calculus/euler.py`: `euler_equations`, the Euler-Lagrange
//! equations of a Lagrangian.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::traverse::post_order;

/// Every multiset of `k` items of `items`, in the order of Python's
/// `itertools.combinations_with_replacement`.
fn combinations_with_replacement(items: &[Expr], k: usize) -> Vec<Vec<Expr>> {
    let mut out = vec![];
    let mut idx = vec![0usize; k];
    if items.is_empty() {
        return out;
    }
    loop {
        out.push(idx.iter().map(|&i| items[i].clone()).collect());
        let Some(i) = (0..k).rev().find(|&i| idx[i] != items.len() - 1) else {
            return out;
        };
        let v = idx[i] + 1;
        for j in idx.iter_mut().skip(i) {
            *j = v;
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EulerContext {
    /// `euler_equations(L, funcs, vars)` for validated `funcs` (applied
    /// functions of exactly the symbols `vars`).
    fn euler_equations(&self, l: &Expr, funcs: &[Expr], vars: &[Expr]) -> Result<Vec<Expr>>;
}

impl EulerContext for crate::Context {
    fn euler_equations(&self, l: &Expr, funcs: &[Expr], vars: &[Expr]) -> Result<Vec<Expr>> {
        // the highest derivative order of the functions in L
        let mut order = 0usize;
        for d in post_order(std::slice::from_ref(l)) {
            if !matches!(d.node(), Node::Compound(Compound::Derivative, _)) {
                continue;
            }
            if !funcs.contains(&d.args()[0]) {
                continue;
            }
            let mut n = 0usize;
            for t in &d.args()[1..] {
                n += t.args()[1].to_string().parse::<usize>().unwrap_or(0);
            }
            order = order.max(n);
        }
        let one = self.one();
        let mut eqns = vec![];
        for f in funcs {
            let mut eq = self.derivative_(l, vec![(f.clone(), one.clone())], true)?;
            for i in 1..=order {
                let sign = self.integer(if i % 2 == 0 { 1 } else { -1 });
                for p in combinations_with_replacement(vars, i) {
                    let vc: Vec<(Expr, Expr)> =
                        p.iter().map(|v| (v.clone(), one.clone())).collect();
                    let df = self.derivative_(f, vc.clone(), true)?;
                    let mut vc2 = vec![(df, one.clone())];
                    vc2.extend(vc);
                    let t = self.derivative_(l, vc2, true)?;
                    eq = self.add_(vec![eq, self.mul_(vec![sign.clone(), t])]);
                }
            }
            let new_eq = self.relational(Compound::Equality, &eq, &self.zero())?;
            if matches!(new_eq.node(), Node::Compound(Compound::Equality, _)) {
                eqns.push(new_eq);
            }
        }
        Ok(eqns)
    }
}
