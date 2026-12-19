//! `AntiSymmetricTensor`, `PermutationOperator` and
//! `simplify_index_permutations`.
#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;

use super::operators::index_key;
use super::{SqClass, SqErrorKind, is_sq_error};
use crate::order::{sort_key, sympy_args};
use crate::{Expr, Result};

/// `default_sort_key` of a list of expressions.
fn list_key_cmp(a: &[Expr], b: &[Expr]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| {
        a.iter()
            .zip(b)
            .map(|(x, y)| sort_key(x).cmp(&sort_key(y)))
            .find(|o| *o != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    })
}

/// `_get_indices(expr, ind)`: the indices of `ind` among the arguments of
/// `expr`, depth first.
fn get_indices(expr: &Expr, ind: &[Expr]) -> Vec<Expr> {
    let mut result = Vec::new();
    for arg in sympy_args(expr) {
        if ind.contains(&arg) {
            result.push(arg);
        } else if !arg.args().is_empty() {
            result.extend(get_indices(&arg, ind));
        }
    }
    result
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantTensorsContext {
    /// `AntiSymmetricTensor(symbol, upper, lower)`.
    fn sq_antisymmetric_tensor(
        &self,
        symbol: &Expr,
        upper: Vec<Expr>,
        lower: Vec<Expr>,
    ) -> Result<Expr>;
    /// `PermutationOperator(i, j)`, its indices in canonical order.
    fn sq_permutation_operator(&self, i: &Expr, j: &Expr) -> Result<Expr>;
    /// `P.get_permuted(expr)`: `-expr` with the two indices swapped, if it
    /// has both.
    fn sq_get_permuted(&self, p: &Expr, expr: &Expr) -> Result<Expr>;
    /// `simplify_index_permutations(expr, permutation_operators)`.
    fn sq_simplify_index_permutations(&self, expr: &Expr, perms: &[Expr]) -> Result<Expr>;
}

impl SecondquantTensorsContext for crate::Context {
    fn sq_antisymmetric_tensor(
        &self,
        symbol: &Expr,
        upper: Vec<Expr>,
        lower: Vec<Expr>,
    ) -> Result<Expr> {
        let key = |e: &Expr| Some(index_key(e));
        let sorted = super::sort_anticommuting(&upper, key)
            .and_then(|u| super::sort_anticommuting(&lower, key).map(|l| (u, l)));
        let ((upper, signu), (lower, signl)) = match sorted {
            Ok(v) => v,
            Err(e) if is_sq_error(&e, SqErrorKind::ViolationOfPauliPrinciple) => {
                return Ok(self.zero());
            }
            Err(e) => return Err(e),
        };
        let t = self.sq_raw(
            SqClass::AntiSymmetricTensor,
            vec![symbol.clone(), self.tuple_(upper), self.tuple_(lower)],
        );
        Ok(if (signu + signl) % 2 == 1 {
            self.neg_(&t)
        } else {
            t
        })
    }
    fn sq_permutation_operator(&self, i: &Expr, j: &Expr) -> Result<Expr> {
        let (i, j) = if sort_key(j) < sort_key(i) {
            (j, i)
        } else {
            (i, j)
        };
        Ok(self.sq_raw(SqClass::PermutationOperator, vec![i.clone(), j.clone()]))
    }
    fn sq_get_permuted(&self, p: &Expr, expr: &Expr) -> Result<Expr> {
        let (i, j) = (&p.args()[0], &p.args()[1]);
        if self.sq_has(expr, i) && self.sq_has(expr, j) {
            let tmp = self.dummy(None, &[], None)?;
            let e = self.subs(expr, i, &tmp)?;
            let e = self.subs(&e, j, i)?;
            let e = self.subs(&e, &tmp, j)?;
            Ok(self.mul_(vec![self.int(-1), e]))
        } else {
            Ok(expr.clone())
        }
    }
    fn sq_simplify_index_permutations(&self, expr: &Expr, perms: &[Expr]) -> Result<Expr> {
        let expr = self.expand(expr)?;
        if !matches!(expr.node(), crate::Node::Add(_)) {
            return Ok(expr);
        }
        let choose = |a: &Expr, b: &Expr, ind: &[Expr]| -> Expr {
            if list_key_cmp(&get_indices(b, ind), &get_indices(a, ind)) == Ordering::Less {
                b.clone()
            } else {
                a.clone()
            }
        };
        let remove = |v: &mut Vec<Expr>, x: &Expr| -> bool {
            match v.iter().position(|y| y == x) {
                Some(i) => {
                    v.remove(i);
                    true
                }
                None => false,
            }
        };
        let add_set = |v: &mut Vec<Expr>, x: Expr| {
            if !v.contains(&x) {
                v.push(x);
            }
        };
        let mut terms: Vec<Expr> = Vec::new();
        for t in sympy_args(&expr) {
            add_set(&mut terms, t);
        }
        for p in perms {
            let mut new_terms: Vec<Expr> = Vec::new();
            let mut on_hold: Vec<Expr> = Vec::new();
            while let Some(term) = (!terms.is_empty()).then(|| terms.remove(0)) {
                let permuted = self.sq_get_permuted(p, &term)?;
                if terms.contains(&permuted) || on_hold.contains(&permuted) {
                    if !remove(&mut terms, &permuted) {
                        remove(&mut on_hold, &permuted);
                    }
                    let keep = choose(&term, &permuted, p.args());
                    add_set(&mut new_terms, self.mul_(vec![p.clone(), keep]));
                } else {
                    let permuted1 = permuted;
                    let permuted =
                        self.sq_substitute_dummies(&permuted1, false, &Default::default())?;
                    if permuted1 == permuted {
                        add_set(&mut on_hold, term);
                    } else if terms.contains(&permuted) || on_hold.contains(&permuted) {
                        if !remove(&mut terms, &permuted) {
                            remove(&mut on_hold, &permuted);
                        }
                        let keep = choose(&term, &permuted, p.args());
                        add_set(&mut new_terms, self.mul_(vec![p.clone(), keep]));
                    } else {
                        add_set(&mut new_terms, term);
                    }
                }
            }
            terms = new_terms;
            for t in on_hold {
                add_set(&mut terms, t);
            }
        }
        Ok(self.add_(terms))
    }
}
