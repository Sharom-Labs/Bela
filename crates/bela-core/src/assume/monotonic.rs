//! `_monotonic_sign` from `sympy/core/exprtools.py`: a value whose sign is
//! that of `e` everywhere, used by the sign handlers of `Add`.
//!
//! The single-variable polynomial case needs the real roots of the
//! derivative; it is ported for derivatives that are numbers, and gives up
//! otherwise.

// Branches are kept in the same shape as SymPy's code.
#![allow(
    clippy::if_same_then_else,
    clippy::collapsible_if,
    clippy::collapsible_else_if
)]

use super::{Fact, ask};
use crate::expr::{Context, Expr, Node};
use crate::hash::ExprMap;
use crate::traverse::post_order;

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

thread_local! {
    /// The sign dummies by (context, name), kept alive like SymPy's
    /// module-level `_eps` so that the facts derived about them and the
    /// sums built from them stay cached between queries.
    static DUMMIES: std::cell::RefCell<Vec<(usize, &'static str, Expr)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn clear_dummies() {
    let d = DUMMIES.with_borrow_mut(std::mem::take);
    drop(d);
}

/// SymPy's `_eps`: a positive dummy.
fn eps(c: &Context) -> Expr {
    dummy(c, "_eps", Fact::Positive)
}

/// A dummy with the given sign assumption, standing for "some value with
/// this sign".
fn dummy(c: &Context, name: &'static str, fact: Fact) -> Expr {
    let ctx = std::sync::Arc::as_ptr(&c.0) as usize;
    if let Some(e) = DUMMIES.with_borrow(|d| {
        d.iter()
            .find(|(k, n, _)| *k == ctx && *n == name)
            .map(|(.., e)| e.clone())
    }) {
        return e;
    }
    let e = c.symbol_with(name, &[(fact, true)]).expect("consistent");
    DUMMIES.with_borrow_mut(|d| {
        // Contexts are few: a bound keeps short-lived ones from piling up.
        if d.len() >= 64 {
            d.clear();
        }
        d.push((ctx, name, e.clone()));
    });
    e
}

fn free_symbols(e: &Expr) -> Vec<Expr> {
    post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(|n| matches!(n.node(), Node::Symbol(_)))
        .collect()
}

/// `e.is_polynomial()` in all its free symbols.
fn is_polynomial(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .all(|n| match n.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
            Node::Special(_) => true,
            Node::Pow([b, x]) => {
                b.is_constant()
                    || matches!(x.as_number(), Some(crate::Number::Integer(i)) if !i.is_negative())
            }
            Node::Func(..)
            | Node::Apply(..)
            | Node::Compound(..)
            | Node::Opaque(..)
            | Node::Str(_) => n.is_constant(),
        })
}

fn has_symbolic_pow(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Pow(_)) && !n.is_constant())
}

/// `_monotonic_sign(e)`.
pub(crate) fn monotonic_sign(e: &Expr) -> Option<Expr> {
    let c = e.context();
    if !t(e, Fact::ExtendedReal) {
        return None;
    }
    let neg = c.neg_(e);
    if matches!(neg.node(), Node::Symbol(_)) {
        return monotonic_sign(&neg).map(|v| c.neg_(&v));
    }
    if !matches!(e.node(), Node::Add(_)) && c.as_numer_denom(e).1.is_constant() {
        let s = e;
        let int = |v: i64| Some(c.int(v));
        if t(s, Fact::Prime) {
            return if t(s, Fact::Odd) { int(3) } else { int(2) };
        } else if t(s, Fact::Composite) {
            return if t(s, Fact::Odd) { int(9) } else { int(4) };
        } else if t(s, Fact::Positive) {
            if t(s, Fact::Even) {
                return if ask(s, Fact::Prime) == Some(false) {
                    int(4)
                } else {
                    int(2)
                };
            } else if t(s, Fact::Integer) {
                return int(1);
            }
            return Some(eps(&c));
        } else if t(s, Fact::ExtendedNegative) {
            if t(s, Fact::Even) {
                return int(-2);
            } else if t(s, Fact::Integer) {
                return int(-1);
            }
            return Some(c.neg_(&eps(&c)));
        }
        if t(s, Fact::Zero) || t(s, Fact::ExtendedNonpositive) || t(s, Fact::ExtendedNonnegative) {
            return int(0);
        }
        return None;
    }
    let free = free_symbols(e);
    if free.len() == 1 {
        let x = &free[0];
        if is_polynomial(e) {
            let mut x0 = monotonic_sign(x)?;
            let e0 = eps(&c);
            if x0 == e0 || x0 == c.neg_(&e0) {
                x0 = c.zero();
            }
            let d = crate::diff::diff(e, x).ok()?;
            // The real roots of the derivative: `real_roots(d)`, else (for
            // coefficients it can't isolate roots over) the real ones of
            // `roots(d, x)`.
            let currentroots: Vec<Expr> = if d.is_constant() {
                vec![]
            } else {
                match crate::ext::polys::polys().univariate_roots(&c, &d, x)? {
                    Ok(rs) => rs,
                    Err(rs) => rs
                        .into_iter()
                        .filter(|r| t(r, Fact::ExtendedReal))
                        .collect(),
                }
            };
            let map: ExprMap<Expr> = [(x.clone(), x0.clone())].into_iter().collect();
            let y = c.xreplace_one(e, &map);
            let (yp, yn) = (ask(&y, Fact::Nonnegative), ask(&y, Fact::Nonpositive));
            let (dp, dn) = (t(&d, Fact::Positive), t(&d, Fact::Negative));
            let all_roots = |f: Fact| currentroots.iter().all(|r| t(&c.sub_(r, &x0), f));
            if t(x, Fact::Nonnegative) && all_roots(Fact::Nonpositive) {
                if yp == Some(true) && dp {
                    if !y.is_zero() {
                        return Some(if t(&y, Fact::Positive) {
                            y
                        } else {
                            dummy(&c, "_pos", Fact::Positive)
                        });
                    }
                    return Some(dummy(&c, "_nneg", Fact::Nonnegative));
                }
                if yn == Some(true) && dn {
                    if !y.is_zero() {
                        return Some(if t(&y, Fact::Negative) {
                            y
                        } else {
                            dummy(&c, "_neg", Fact::Negative)
                        });
                    }
                    return Some(dummy(&c, "_npos", Fact::Nonpositive));
                }
            } else if t(x, Fact::Nonpositive) && all_roots(Fact::Nonnegative) {
                if yp == Some(true) && dn {
                    return Some(if !y.is_zero() {
                        dummy(&c, "_pos", Fact::Positive)
                    } else {
                        dummy(&c, "_nneg", Fact::Nonnegative)
                    });
                }
                if yn == Some(true) && dp {
                    return Some(if !y.is_zero() {
                        dummy(&c, "_neg", Fact::Negative)
                    } else {
                        dummy(&c, "_npos", Fact::Nonpositive)
                    });
                }
            }
        } else {
            let (n, d) = c.as_numer_denom(e);
            let den = if n.is_constant() {
                monotonic_sign(&d)
            } else if !d.is_constant() && monotonic_sign(&n).is_some() {
                monotonic_sign(&d)
            } else {
                None
            };
            if let Some(den) = den {
                if t(&den, Fact::Positive) || t(&den, Fact::Negative) {
                    let v = c.mul_(vec![n, den]);
                    if t(&v, Fact::Positive) {
                        return Some(dummy(&c, "_pos", Fact::Positive));
                    } else if t(&v, Fact::Nonnegative) {
                        return Some(dummy(&c, "_nneg", Fact::Nonnegative));
                    } else if t(&v, Fact::Negative) {
                        return Some(dummy(&c, "_neg", Fact::Negative));
                    } else if t(&v, Fact::Nonpositive) {
                        return Some(dummy(&c, "_npos", Fact::Nonpositive));
                    }
                }
            }
        }
        return None;
    }
    let (co, a) = c.as_coeff_add(e);
    let mut v = None;
    if !is_polynomial(&a) {
        let (n, d) = c.as_numer_denom(&a);
        if !(n.is_constant() || d.is_constant()) {
            return None;
        }
        let pows_integer = post_order(std::slice::from_ref(&a))
            .iter()
            .all(|p| match p.node() {
                Node::Pow([_, x]) => matches!(x.as_number(), Some(crate::Number::Integer(_))),
                _ => true,
            });
        if matches!(a.node(), Node::Mul(_) | Node::Pow(_))
            && t(&a, Fact::Rational)
            && pows_integer
            && (t(&a, Fact::Positive) || t(&a, Fact::Negative))
        {
            let mut acc = c.one();
            for ai in c.make_mul_args(&a) {
                if ai.is_constant() {
                    acc = c.mul_(vec![acc, ai]);
                    continue;
                }
                let mut reps: ExprMap<Expr> = ExprMap::default();
                for x in free_symbols(&ai) {
                    reps.insert(x.clone(), monotonic_sign(&x)?);
                }
                acc = c.mul_(vec![acc, c.xreplace_one(&ai, &reps)]);
            }
            v = Some(acc);
        }
    } else if !co.is_zero() {
        if !has_symbolic_pow(&a) && (t(&a, Fact::Nonpositive) || t(&a, Fact::Nonnegative)) {
            let mut p: ExprMap<Expr> = ExprMap::default();
            for i in free_symbols(&a) {
                let s = monotonic_sign(&i)?;
                let s = if s.is_zero() {
                    if t(&i, Fact::Nonnegative) {
                        eps(&c)
                    } else {
                        c.neg_(&eps(&c))
                    }
                } else {
                    s
                };
                p.insert(i, s);
            }
            v = Some(c.xreplace_one(&a, &p));
        }
    }
    let v = v?;
    let rv = c.add_(vec![v.clone(), co.expr(&c)]);
    let zero_eps: ExprMap<Expr> = [(eps(&c), c.zero())].into_iter().collect();
    if t(&v, Fact::Nonnegative) && t(&rv, Fact::Positive) {
        return Some(c.xreplace_one(&rv, &zero_eps));
    }
    if t(&v, Fact::Nonpositive) && t(&rv, Fact::Negative) {
        return Some(c.xreplace_one(&rv, &zero_eps));
    }
    None
}
