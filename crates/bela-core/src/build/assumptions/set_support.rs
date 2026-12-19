//! General relation, dependence and bound-symbol helpers.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::set_node::{is_false, is_true};

/// `flatten([sym])`: the symbols of a signature, nested tuples flattened.
pub fn flat_symbols(sym: &Expr) -> Vec<Expr> {
    fn go(e: &Expr, out: &mut Vec<Expr>) {
        if matches!(e.node(), Node::Compound(Compound::Tuple, _)) {
            e.args().iter().for_each(|a| go(a, out));
        } else {
            out.push(e.clone());
        }
    }
    let mut out = vec![];
    go(sym, &mut out);
    out
}

/// SymPy's `fuzzy_bool` of a Boolean: `true` and `false` decide, anything
/// else is unknown.
pub fn fuzzy_bool(e: &Expr) -> Option<bool> {
    if is_true(e) {
        Some(true)
    } else if is_false(e) {
        Some(false)
    } else {
        None
    }
}

/// `as_independent`'s dependence test: a symbol must be free in `e`,
/// anything else only occur in it.
fn has(c: &Context, e: &Expr, x: &Expr) -> bool {
    if !crate::traverse::post_order(std::slice::from_ref(e)).contains(x) {
        return false;
    }
    !matches!(x.node(), Node::Symbol(_)) || c.free_symbols(e).contains(x)
}

impl Context {
    /// `a <op> b` as Python's operators build it: when `b`'s class is a
    /// strict subclass of `a`'s (a `Dummy` or `Wild` against a `Symbol`),
    /// Python calls `b`'s reflected method, giving the reversed relation.
    pub fn py_rel(&self, k: Compound, a: &Expr, b: &Expr) -> Result<Expr> {
        let class = crate::order::class_name;
        let ineq = !matches!(k, Compound::Equality | Compound::Unequality);
        if ineq && class(a) == "Symbol" && matches!(class(b), "Dummy" | "Wild") {
            let r = match k {
                Compound::StrictLessThan => Compound::StrictGreaterThan,
                Compound::StrictGreaterThan => Compound::StrictLessThan,
                Compound::LessThan => Compound::GreaterThan,
                Compound::GreaterThan => Compound::LessThan,
                k => k,
            };
            return self.relational(r, b, a);
        }
        self.relational(k, a, b)
    }

    /// `bool(rel)` for a relational that must evaluate.
    pub fn rel_truth(&self, e: &Expr) -> Result<bool> {
        fuzzy_bool(e).ok_or_else(|| Error::RelationalTruth(e.clone()))
    }

    /// `e.as_independent(x)` for a sum (`as_Add=True`): the terms free of
    /// `x`, and the rest.
    pub fn indep_add(&self, e: &Expr, x: &Expr) -> (Expr, Expr) {
        let (dep, ind): (Vec<Expr>, Vec<Expr>) = self
            .make_add_args(e)
            .into_iter()
            .partition(|t| has(self, t, x));
        (self.add_(ind), self.raw_add(dep))
    }

    /// `e.as_independent(x, as_Add=False)`: the factors free of `x`, and
    /// the rest.
    pub fn indep_mul(&self, e: &Expr, x: &Expr) -> (Expr, Expr) {
        self.as_independent(e, std::slice::from_ref(x), Some(false))
    }

    /// Whether `b` has a relational in its one free symbol with a function
    /// that may be periodic (or a `Mod` of it), whose `as_set` SymPy
    /// may refuse.
    pub fn as_set_periodic(&self, b: &Expr) -> bool {
        use crate::expr::Func;
        let free = self.free_symbols(b);
        if free.len() != 1 {
            return false;
        }
        let x = free.into_iter().next().unwrap();
        crate::traverse::post_order(std::slice::from_ref(b))
            .iter()
            .any(|n| match n.node() {
                Node::Func(Func::Mod, a) => {
                    crate::assume::is_number(&a[1]) && self.free_symbols(&a[0]).contains(&x)
                }
                Node::Func(
                    Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc,
                    a,
                ) => self.free_symbols(&a[0]).contains(&x),
                _ => false,
            })
    }

    /// `expr.is_polynomial(gv)`.
    pub fn is_polynomial_in(&self, e: &Expr, x: &Expr) -> bool {
        if e == x {
            return true;
        }
        if !self.free_symbols(e).contains(x) {
            return true;
        }
        match e.node() {
            Node::Add(a) | Node::Mul(a) => a.iter().all(|t| self.is_polynomial_in(t, x)),
            Node::Pow([b, n]) => {
                if matches!(b.node(), Node::Special(Special::E)) {
                    return false;
                }
                if crate::traverse::post_order(std::slice::from_ref(n)).contains(x) {
                    return false;
                }
                matches!(n.as_number(), Some(crate::number::Number::Integer(i)) if !i.is_negative())
                    && self.is_polynomial_in(b, x)
            }
            _ => false,
        }
    }
}
