//! `sympy.physics.continuum_mechanics`: the computations of the truss,
//! cable, arch and beam classes over expressions; the bindings keep the
//! classes' state.
#[allow(unused_imports)]
use crate::prelude::*;
pub mod arch;
pub mod beam;
pub mod beam3d;
pub mod cable;
pub mod truss;

use crate::expr::{Func, Special};
use crate::{Compound, Error, Expr, Node, Result};

/// Python's truth of a comparison's result: `True`/`False`, else the
/// `TypeError` of an undecided relational.
fn truth(r: Expr) -> Result<bool> {
    match r.node() {
        Node::Special(Special::True) => Ok(true),
        Node::Special(Special::False) => Ok(false),
        _ => Err(Error::RelationalTruth(r)),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ContinuumContextInternal {
    /// `bool(a < b)` (and the other orders) for expressions, as Python's
    /// `Expr.__lt__`: numbers ordered directly, else the relational's
    /// truth.
    fn cm_py_compare(&self, k: Compound, a: &Expr, b: &Expr) -> Result<bool>;
    fn cm_py_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `a == b` for expressions (structural, or equal `PurePoly`s).
    fn cm_py_eq(a: &Expr, b: &Expr) -> bool;
    /// The order in which Python's `sorted` (CPython 3.13+, for fewer than
    /// 64 items) arranges `n` items compared with `lt(i, j)` (`items[i] <
    /// items[j]`): the same comparisons in the same order, so an undecided
    /// one raises where Python's would.
    fn cm_py_sorted(n: usize, lt: impl FnMut(usize, usize) -> Result<bool>) -> Result<Vec<usize>>;
    /// `Piecewise(*pairs)` as Python builds it: each `(expr, cond)` an
    /// `ExprCondPair`, false conditions dropped, nothing after a true one.
    fn cm_py_piecewise(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr>;
    /// `e.subs({old: new, ...})`: a dict's pairs in the order SymPy applies
    /// an unordered collection.
    fn cm_subs_unordered(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
    /// `cos(pi*deg/180)`-style trigonometry of an angle in degrees.
    fn cm_trig_deg(&self, f: Func, deg: &Expr) -> Result<Expr>;
    fn cm_f(&self, f: Func, a: &Expr) -> Result<Expr>;
    /// `x**n` with an integer exponent.
    fn cm_pow_n(&self, x: &Expr, n: i64) -> Result<Expr>;
    /// `bool(e)` of an expression: false only for a zero number.
    fn cm_py_truthy(e: &Expr) -> bool;
}

impl ContinuumContextInternal for crate::Context {
    fn cm_py_compare(&self, k: Compound, a: &Expr, b: &Expr) -> Result<bool> {
        if a.as_number().is_some()
            && let Some(ord) = self.number_order(a, b)
        {
            return Ok(match k {
                Compound::StrictLessThan => ord.is_lt(),
                Compound::LessThan => ord.is_le(),
                Compound::StrictGreaterThan => ord.is_gt(),
                _ => ord.is_ge(),
            });
        }
        truth(self.relational(k, a, b)?)
    }
    fn cm_py_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.cm_py_compare(Compound::StrictLessThan, a, b)
    }
    fn cm_py_eq(a: &Expr, b: &Expr) -> bool {
        a == b || bela_polytools::pure_eq(a, b)
    }
    fn cm_py_sorted(
        n: usize,
        mut lt: impl FnMut(usize, usize) -> Result<bool>,
    ) -> Result<Vec<usize>> {
        let mut a: Vec<usize> = (0..n).collect();
        if n < 2 {
            return Ok(a);
        }
        // count_run
        let mut run = 1;
        while run < n && !lt(a[run], a[run - 1])? {
            run += 1;
        }
        if run < n {
            let mut descending = true;
            if run > 1 {
                if lt(a[0], a[run - 1])? {
                    descending = false;
                } else {
                    a[..run].reverse();
                }
            }
            if descending {
                run += 1;
                let mut neq = 0;
                let reverse_last = |a: &mut Vec<usize>, run: usize, neq: &mut usize| {
                    if *neq > 0 {
                        *neq += 1;
                        a[run - *neq..run].reverse();
                        *neq = 0;
                    }
                };
                while run < n {
                    if lt(a[run], a[run - 1])? {
                        reverse_last(&mut a, run, &mut neq);
                    } else if lt(a[run - 1], a[run])? {
                        break;
                    } else {
                        neq += 1;
                    }
                    run += 1;
                }
                reverse_last(&mut a, run, &mut neq);
                a[..run].reverse();
                while run < n && !lt(a[run], a[run - 1])? {
                    run += 1;
                }
            }
        }
        // binarysort
        for ok in run..n {
            let pivot = a[ok];
            let (mut l, mut r) = (0, ok);
            while l < r {
                let m = (l + r) >> 1;
                if lt(pivot, a[m])? {
                    r = m;
                } else {
                    l = m + 1;
                }
            }
            a.remove(ok);
            a.insert(l, pivot);
        }
        Ok(a)
    }
    fn cm_py_piecewise(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
        let mut args = Vec::with_capacity(pairs.len());
        for (e, c) in pairs {
            let c = if crate::traverse::post_order(std::slice::from_ref(&c))
                .iter()
                .any(|n| matches!(n.node(), Node::Func(Func::Piecewise, _)))
            {
                self.expr_cond(&c)?
            } else {
                c
            };
            match c.node() {
                Node::Special(Special::False) => continue,
                Node::Special(Special::True) => {
                    args.push(self.expr_cond_pair(&e, &c));
                    break;
                }
                _ => args.push(self.expr_cond_pair(&e, &c)),
            }
        }
        self.func(Func::Piecewise, &args)
    }
    fn cm_subs_unordered(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        self.subs_dict(e, pairs)
    }
    fn cm_trig_deg(&self, f: Func, deg: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let rad = self.div(&self.mul([pi, deg.clone()])?, &self.int(180))?;
        self.func(f, &[rad])
    }
    fn cm_f(&self, f: Func, a: &Expr) -> Result<Expr> {
        self.func(f, std::slice::from_ref(a))
    }
    fn cm_pow_n(&self, x: &Expr, n: i64) -> Result<Expr> {
        self.pow(x, &self.int(n))
    }
    fn cm_py_truthy(e: &Expr) -> bool {
        !e.as_number().is_some_and(|n| n.is_zero())
    }
}
