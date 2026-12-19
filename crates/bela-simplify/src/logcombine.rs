//! `logcombine` from `sympy/simplify/simplify.py`, and `bottom_up` from
//! `sympy/core/traversal.py`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::expr::{Expr, Func, Node};
use crate::number::Number;
use crate::order::{ordered, sympy_args};

/// `log1`: each key (the other factors) with its `(coefficients, log)`
/// items, in insertion order.
type Log1 = Vec<(Vec<Expr>, Vec<(Vec<Expr>, Expr)>)>;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LogcombineContext {
    /// `logcombine(expr, force)`.
    fn logcombine_run(&self, e: &Expr, force: bool) -> Expr;
}

impl LogcombineContext for crate::Context {
    fn logcombine_run(&self, e: &Expr, force: bool) -> Expr {
        self.bottom_up(e, &mut |rv| self.logcombine_step(rv, force))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LogcombineContextInternal {
    /// `log(x, evaluate=False)`.
    fn log_raw(&self, x: &Expr) -> Expr;
    fn logcombine_step(&self, rv: &Expr, force: bool) -> Expr;
}

impl LogcombineContextInternal for crate::Context {
    fn log_raw(&self, x: &Expr) -> Expr {
        self.intern(Node::Func(Func::Log, vec![x.clone()].into()))
    }
    fn logcombine_step(&self, rv: &Expr, force: bool) -> Expr {
        if !matches!(rv.node(), Node::Add(_) | Node::Mul(_)) {
            return rv.clone();
        }
        let gooda = |a: &Expr| {
            a.as_number() != Some(&Number::int(-1))
                && (facts(a).extended_real() == Some(true)
                    || force && facts(a).extended_real() != Some(false))
        };
        let goodlog = |l: &Expr| {
            let a = &l.args()[0];
            facts(a).positive() == Some(true) || force && facts(a).nonpositive() != Some(false)
        };
        let is_log = |a: &Expr| matches!(a.node(), Node::Func(Func::Log, _));
        let mut other: Vec<Expr> = vec![];
        // (ot, co, lo)
        let mut logs: Vec<(Vec<Expr>, Vec<Expr>, Vec<Expr>)> = vec![];
        // log1: key (a tuple of factors), [(co, log)] in insertion order.
        let mut log1: Log1 = vec![];
        let add_to = |log1: &mut Log1, k: Vec<Expr>, v: (Vec<Expr>, Expr)| match log1
            .iter_mut()
            .find(|(kk, _)| *kk == k)
        {
            Some(e) => e.1.push(v),
            None => log1.push((k, vec![v])),
        };
        for a in self.make_add_args(rv) {
            if is_log(&a) && goodlog(&a) {
                add_to(&mut log1, vec![], (vec![], a));
            } else if !matches!(a.node(), Node::Mul(_)) {
                other.push(a);
            } else {
                let (mut ot, mut co, mut lo) = (vec![], vec![], vec![]);
                for ai in sympy_args(&a) {
                    let neg_rational = matches!(
                        ai.as_number(),
                        Some(n @ (Number::Integer(_) | Number::Rational(_))) if n.is_negative()
                    );
                    if neg_rational {
                        ot.push(self.int(-1));
                        co.push(self.neg_(&ai));
                    } else if is_log(&ai) && goodlog(&ai) {
                        lo.push(ai);
                    } else if gooda(&ai) {
                        co.push(ai);
                    } else {
                        ot.push(ai);
                    }
                }
                if lo.len() > 1 {
                    logs.push((ot, co, lo));
                } else if let Some(l) = lo.pop() {
                    add_to(&mut log1, ot, (co, l));
                } else {
                    other.push(a);
                }
            }
        }
        if other.len() == 1 && is_log(&other[0]) {
            let l = other.pop().unwrap();
            add_to(&mut log1, vec![], (vec![], l));
        }
        // `all(len(log1[k]) == 1 and log1[k][0] == [] ...)` is only true
        // when log1 is empty.
        if logs.is_empty() && log1.is_empty() {
            return rv.clone();
        }
        for (o, e, l) in logs {
            let mut l = l;
            ordered(&mut l);
            let first = l.remove(0);
            let mut ex = self.func_(Func::Log, vec![self.pow_(&first.args()[0], &self.mul_(e))]);
            for li in l {
                ex = self.func_(Func::Log, vec![self.pow_(&li.args()[0], &ex)]);
            }
            let c = self.mul_(o);
            if is_log(&ex) {
                add_to(&mut log1, vec![c], (vec![], ex));
            } else {
                other.push(self.mul_(vec![c, ex]));
            }
        }
        // Rekey by Mul(*k), each a log of the combined argument.
        let mut combined: Vec<(Expr, Expr)> = vec![];
        for (k, items) in log1 {
            let factors: Vec<Expr> = items
                .into_iter()
                .map(|(c, l)| self.pow_(&l.args()[0], &self.mul_(c)))
                .collect();
            let inner = self.logcombine(&self.mul_(factors), force);
            let key = self.mul_(k);
            let v = self.log_raw(&inner);
            match combined.iter_mut().find(|(kk, _)| *kk == key) {
                Some(e) => e.1 = v,
                None => combined.push((key, v)),
            }
        }
        let mut keys: Vec<Expr> = combined.iter().map(|(k, _)| k.clone()).collect();
        ordered(&mut keys);
        let take = |combined: &mut Vec<(Expr, Expr)>, k: &Expr| -> Option<Expr> {
            let i = combined.iter().position(|(kk, _)| kk == k)?;
            Some(combined.remove(i).1)
        };
        for k in keys {
            if !combined.iter().any(|(kk, _)| *kk == k) {
                continue;
            }
            let nk = self.neg_(&k);
            if combined.iter().any(|(kk, _)| *kk == nk) {
                let (mut num, mut den) = (k.clone(), nk);
                if self.count_ops(&num) > self.count_ops(&den) {
                    std::mem::swap(&mut num, &mut den);
                }
                let ln = take(&mut combined, &num).unwrap();
                // A coefficient can be its own negative (notably zoo).
                // The first pop then removes the denominator key too. Match
                // SymPy's second dict.pop raising KeyError, not a Rust panic.
                let Some(ld) = take(&mut combined, &den) else {
                    crate::build::defer_error(crate::Error::KeyExpr(den));
                    return rv.clone();
                };
                let q = self.div_(&ln.args()[0], &ld.args()[0]);
                other.push(self.mul_(vec![num, self.log_raw(&q)]));
            } else {
                let l = take(&mut combined, &k).unwrap();
                other.push(self.mul_(vec![k, l]));
            }
        }
        self.add_(other)
    }
}
