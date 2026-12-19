//! Reordering bosonic and fermionic operator expressions
//! (`operatorordering.py`): `normal_order` and `normal_ordered_form`.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::Cell;

use super::fermion::is_annihilation;
use super::registry::{QRole, is};
use crate::display::to_str;
use crate::order::sympy_args;
use crate::{Expr, Node, Result};

/// The options of a reordering, and whether it gave up ("Too many
/// recursions, aborting").
pub struct Ordering {
    pub independent: bool,
    pub recursive_limit: i64,
    pub aborted: Cell<usize>,
}

fn ladder(e: &Expr) -> bool {
    is(e, QRole::FermionOp) || is(e, QRole::BosonOp)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumOperatororderingContext {
    /// `normal_ordered_form(expr, independent, recursive_limit,
    /// _recursive_depth)`.
    fn normal_ordered_form_at(&self, e: &Expr, o: &Ordering, depth: i64) -> Result<Expr>;
    /// `normal_order(expr, recursive_limit, _recursive_depth)`.
    fn normal_order_at(&self, e: &Expr, o: &Ordering, depth: i64) -> Result<Expr>;
}

impl QuantumOperatororderingContext for crate::Context {
    fn normal_ordered_form_at(&self, e: &Expr, o: &Ordering, depth: i64) -> Result<Expr> {
        if depth > o.recursive_limit {
            o.aborted.set(o.aborted.get() + 1);
            return Ok(e.clone());
        }
        match e.node() {
            Node::Add(_) => {
                let terms = sympy_args(e)
                    .iter()
                    .map(|t| {
                        if matches!(t.node(), Node::Mul(_)) {
                            self.normal_ordered_form_factor(t, o, depth)
                        } else {
                            Ok(t.clone())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(terms))
            }
            Node::Mul(_) => self.normal_ordered_form_factor(e, o, depth),
            _ => Ok(e.clone()),
        }
    }
    fn normal_order_at(&self, e: &Expr, o: &Ordering, depth: i64) -> Result<Expr> {
        if depth > o.recursive_limit {
            o.aborted.set(o.aborted.get() + 1);
            return Ok(e.clone());
        }
        match e.node() {
            Node::Add(_) => {
                let terms = sympy_args(e)
                    .iter()
                    .map(|t| {
                        if matches!(t.node(), Node::Mul(_)) {
                            self.normal_order_factor(t, o, depth)
                        } else {
                            Ok(t.clone())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(terms))
            }
            Node::Mul(_) => self.normal_order_factor(e, o, depth),
            _ => Ok(e.clone()),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumOperatororderingContextInternal {
    /// `_expand_powers(factors)`.
    fn expand_powers(&self, product: &Expr) -> Vec<Expr>;
    fn neg_mul(&self, a: &Expr, b: &Expr) -> Expr;
    /// `_normal_ordered_form_factor(product, ...)`.
    fn normal_ordered_form_factor(&self, product: &Expr, o: &Ordering, depth: i64) -> Result<Expr>;
    /// `_normal_order_factor(product, ...)`.
    fn normal_order_factor(&self, product: &Expr, o: &Ordering, depth: i64) -> Result<Expr>;
}

impl QuantumOperatororderingContextInternal for crate::Context {
    fn expand_powers(&self, product: &Expr) -> Vec<Expr> {
        let mut out = vec![];
        for f in sympy_args(product) {
            if let Node::Pow([b, x]) = f.node()
                && let Some(n) = super::qubit::int_of(x)
                && x.as_number().is_some_and(|k| k.as_integer().is_some())
                && n > 0
            {
                out.extend(std::iter::repeat_n(b.clone(), n as usize));
            } else {
                out.push(f);
            }
        }
        out
    }
    fn neg_mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![self.integer(-1), a.clone(), b.clone()])
    }
    fn normal_ordered_form_factor(&self, product: &Expr, o: &Ordering, depth: i64) -> Result<Expr> {
        let factors = self.expand_powers(product);
        let mut new = vec![];
        let mut n = 0;
        while n + 1 < factors.len() {
            let (cur, next) = (&factors[n], &factors[n + 1]);
            if !(ladder(cur) && ladder(next)) {
                new.push(cur.clone());
                n += 1;
                continue;
            }
            let k1 = (is_annihilation(cur), to_str(&cur.args()[0]));
            let k2 = (is_annihilation(next), to_str(&next.args()[0]));
            if k1 <= k2 {
                new.push(cur.clone());
                n += 1;
                continue;
            }
            n += 2;
            let nc = self.mul_(vec![next.clone(), cur.clone()]);
            let (bosons, fermions) = (
                is(cur, QRole::BosonOp) && is(next, QRole::BosonOp),
                is(cur, QRole::FermionOp) && is(next, QRole::FermionOp),
            );
            if is_annihilation(cur) && !is_annihilation(next) {
                if bosons {
                    let c = if cur.args()[0] != next.args()[0] {
                        if o.independent {
                            self.zero()
                        } else {
                            self.q_role_new(QRole::Commutator, vec![cur.clone(), next.clone()])?
                        }
                    } else {
                        self.one()
                    };
                    new.push(self.add_(vec![nc, c]));
                } else if fermions {
                    let c = if cur.args()[0] != next.args()[0] {
                        if o.independent {
                            self.zero()
                        } else {
                            self.q_role_new(QRole::AntiCommutator, vec![cur.clone(), next.clone()])?
                        }
                    } else {
                        self.one()
                    };
                    new.push(self.add_(vec![self.neg_mul(next, cur), c]));
                }
            } else if is_annihilation(cur) == is_annihilation(next) && fermions {
                new.push(self.neg_mul(next, cur));
            } else {
                new.push(nc);
            }
        }
        if n + 1 == factors.len() {
            new.push(factors[factors.len() - 1].clone());
        }
        if new == factors {
            return Ok(product.clone());
        }
        let e = self.expand(&self.mul_(new))?;
        self.normal_ordered_form_at(&e, o, depth + 1)
    }
    fn normal_order_factor(&self, product: &Expr, o: &Ordering, depth: i64) -> Result<Expr> {
        let factors = self.expand_powers(product);
        let mut new = vec![];
        let mut n = 0;
        while n + 1 < factors.len() {
            let (cur, next) = (&factors[n], &factors[n + 1]);
            let kind = if is(cur, QRole::BosonOp) && is_annihilation(cur) {
                Some(QRole::BosonOp)
            } else if is(cur, QRole::FermionOp) && is_annihilation(cur) {
                Some(QRole::FermionOp)
            } else {
                None
            };
            match kind {
                Some(k) if is(next, k) && !is_annihilation(next) => {
                    new.push(if k == QRole::BosonOp {
                        self.mul_(vec![next.clone(), cur.clone()])
                    } else {
                        self.neg_mul(next, cur)
                    });
                    n += 1;
                }
                _ => new.push(cur.clone()),
            }
            n += 1;
        }
        if n + 1 == factors.len() {
            new.push(factors[factors.len() - 1].clone());
        }
        if new == factors {
            return Ok(product.clone());
        }
        let e = self.expand(&self.mul_(new))?;
        self.normal_order_at(&e, o, depth + 1)
    }
}
