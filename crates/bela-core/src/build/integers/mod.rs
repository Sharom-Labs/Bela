//! `floor`, `ceiling`, `frac` and `Mod`: their `eval` classmethods, the
//! relational methods of the rounding functions, and the rewrites between
//! them.
//!
//! Ported from SymPy 1.14 (`sympy/functions/elementary/integers.py` and
//! `sympy/core/mod.py`), Copyright (c) SymPy Development Team,
//! BSD-3-Clause. Series expansions and `AccumBounds` results are not
//! ported.

mod comparisons;
mod fraction;
mod int_round;
mod modulo;
mod rewrites;
mod rounding;

use super::num::Coeff;
use crate::assume::{facts, fuzzy_and, is_number};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args;
use bela_mp::mpf as mp;
use bela_ntheory::util::PowMod as _;

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

fn is_func(e: &Expr, f: Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

fn is_round(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Floor | Func::Ceiling, _))
}

/// Python's truth value of a number (`bool(e)`): false for an exact or
/// floating zero.
fn is_zero_number(e: &Expr) -> bool {
    e.as_number().is_some_and(Number::is_zero)
}

/// `int_valued(x)`: an Integer, or a Float with no fractional bits.
fn int_valued(e: &Expr) -> bool {
    match e.as_number() {
        Some(Number::Integer(_)) => true,
        Some(Number::Float(f)) => f.is_integer_valued(),
        _ => false,
    }
}

/// `equal_valued(x, y)` for a number `x` and an integer `y`.
fn equal_valued(e: &Expr, v: i64) -> bool {
    e.as_number()
        .is_some_and(|n| n.cmp_value(&Number::int(v)).is_eq())
}

/// `e.has(I)`.
fn has_i(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| is_special(n, Special::ImaginaryUnit))
}

/// `e.count(Mod)`: the number of `Mod` nodes in the tree of `e`, counting
/// repeated subexpressions each time they occur.
fn count_mod(e: &Expr) -> usize {
    let mut memo: crate::hash::ExprMap<usize> = crate::hash::ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let c =
            usize::from(is_func(&n, Func::Mod)) + n.args().iter().map(|a| memo[a]).sum::<usize>();
        memo.insert(n, c);
    }
    memo[e]
}

/// `Number.floor()` (`ceil = false`) and `Number.ceiling()`, for numbers
/// and `oo`, `-oo` and `nan` (which are their own floor and ceiling).
pub(crate) fn number_round(c: &Context, e: &Expr, ceil: bool) -> Option<Expr> {
    match e.node() {
        Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN) => {
            Some(e.clone())
        }
        Node::Number(n) => Some(match number_round_int(n, ceil) {
            Ok(v) => c.number(Number::Integer(v)),
            Err(e) => {
                super::defer_error(e);
                c.zero()
            }
        }),
        _ => None,
    }
}

fn number_round_int(n: &Number, ceil: bool) -> Result<Integer> {
    Ok(match n {
        Number::Integer(i) => i.clone(),
        Number::Rational(r) => {
            let (p, q) = (r.numer(), r.denom());
            if ceil {
                p.neg().div_mod_floor(q).0.neg()
            } else {
                p.div_mod_floor(q).0
            }
        }
        Number::Float(f) => {
            let m = if ceil {
                mp::mpf_ceil(f.mpf(), f.prec(), bela_mp::Rnd::Down)
            } else {
                mp::mpf_floor(f.mpf(), f.prec(), bela_mp::Rnd::Down)
            };
            Integer::from_big(mp::to_int(&m, None).map_err(Error::from)?)
        }
    })
}

/// `NumberSymbol.approximation_interval(Integer)`.
fn approximation_interval(s: Special) -> Option<(i64, i64)> {
    Some(match s {
        Special::Pi => (3, 4),
        Special::E => (2, 3),
        Special::EulerGamma | Special::Catalan => (0, 1),
        Special::GoldenRatio | Special::TribonacciConstant => (1, 2),
        _ => return None,
    })
}

impl Context {
    fn round_(&self, ceil: bool, e: Expr) -> Expr {
        self.func_(if ceil { Func::Ceiling } else { Func::Floor }, vec![e])
    }

    fn round_raw(&self, ceil: bool, e: Expr) -> Expr {
        let f = if ceil { Func::Ceiling } else { Func::Floor };
        self.intern(Node::Func(f, Box::new([e])))
    }

    pub fn mod_(&self, p: &Expr, q: &Expr) -> Expr {
        self.func_(Func::Mod, vec![p.clone(), q.clone()])
    }

    /// `Mod(p, q, evaluate=False)`.
    pub fn mod_unevaluated(&self, p: &Expr, q: &Expr) -> Expr {
        self.mod_raw(p, q)
    }

    fn mod_raw(&self, p: &Expr, q: &Expr) -> Expr {
        self.intern(Node::Func(Func::Mod, Box::new([p.clone(), q.clone()])))
    }
}

/// Python's `pow(b, e, m)` for `e >= 0` and `m != 0`: the result has the
/// sign of `m`.
fn py_pow_mod(
    b: &num_bigint::BigInt,
    e: &num_bigint::BigInt,
    m: &num_bigint::BigInt,
) -> num_bigint::BigInt {
    use num_integer::Integer as _;
    let am = num_traits::Signed::abs(m);
    let r = b.mod_floor(&am).pow_mod(e, &am);
    if m < &num_bigint::BigInt::from(0) && !num_traits::Zero::is_zero(&r) {
        r - am
    } else {
        r
    }
}

impl Context {
    /// A relational node without evaluation (`Lt(a, b, evaluate=False)`).
    pub(crate) fn rel_raw_pub(&self, k: Compound, a: &Expr, b: &Expr) -> Expr {
        self.intern(Node::Compound(k, vec![a.clone(), b.clone()].into()))
    }
}

/// Whether `e` is a SymPy `Number`: a rational, a float, `oo`, `-oo` or
/// `nan`.
fn is_sympy_number(e: &Expr) -> bool {
    e.is_number()
        || matches!(
            e.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
        )
}

impl Context {
    /// `c.approximation_interval(Integer)` (with `integer`) or
    /// `c.approximation_interval(Rational)` for a constant `c` such as
    /// `pi`: bounds `(a, b)` with `a <= c <= b`, or `None` where SymPy
    /// gives none.
    pub fn approximation_interval(&self, e: &Expr, integer: bool) -> Option<(Expr, Expr)> {
        let Node::Special(s) = e.node() else {
            return None;
        };
        if integer {
            let (a, b) = approximation_interval(*s)?;
            return Some((self.int(a), self.int(b)));
        }
        let r = |p: i64, q: i64| self.rat(Integer::Small(p), Integer::Small(q));
        Some(match s {
            Special::Pi => (r(223, 71), r(22, 7)),
            Special::EulerGamma => (r(1, 2), r(3, 5)),
            Special::Catalan => (r(9, 10), self.one()),
            _ => return None,
        })
    }

    /// `Number.floor()` (`ceil = false`) or `Number.ceiling()`.
    pub fn number_floor(&self, e: &Expr, ceil: bool) -> Result<Expr> {
        self.check(e)?;
        number_round(self, e, ceil).ok_or_else(|| Error::Type(format!("{e} is not a Number")))
    }

    /// `a % b` for a SymPy `Number` `a`, as `Integer.__mod__`,
    /// `Rational.__mod__`, `Float.__mod__` and `Infinity.__mod__` compute
    /// it: the remainder of two finite numbers, `nan` for an infinite `a`,
    /// and otherwise `Mod(a, b)`.
    pub fn number_mod_op(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.check_all([a, b])?;
        if is_special(a, Special::Infinity) || is_special(a, Special::NegativeInfinity) {
            return Ok(self.nan());
        }
        if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
            if y.is_zero() {
                // The Python operation each `__mod__` reaches (3.12/3.13
                // wording; the binding rewords it for 3.14): `p % 0` for an
                // Integer (a Float zero becomes `Rational(0)` first) and
                // mpmath's `mpf_mod` of a Float, `(p*q') // 0` for a
                // Rational, and `mpf_div`'s bare error for `Float % Float`.
                return Err(Error::ZeroDivision(
                    match (x, y) {
                        (Number::Float(_), Number::Float(_)) => "",
                        (Number::Rational(_), _) => "integer division or modulo by zero",
                        _ => "integer modulo by zero",
                    }
                    .into(),
                ));
            }
            if let Some(r) = super::compare::number_mod(self, x, y) {
                return Ok(r);
            }
        }
        Ok(self.mod_(a, b))
    }

    /// `Number.__divmod__(a, b)` for SymPy `Number`s `a` and `b`: the
    /// quotient rounded toward negative infinity and the remainder.
    pub fn number_divmod(&self, a: &Expr, b: &Expr) -> Result<(Expr, Expr)> {
        self.check_all([a, b])?;
        if !(is_sympy_number(a) && is_sympy_number(b)) {
            return Err(Error::Type("divmod of non-numbers".into()));
        }
        let nan = |e: &Expr| is_special(e, Special::NaN);
        if facts(a).infinite() == Some(true) || nan(a) || nan(b) {
            return Ok((self.nan(), self.nan()));
        }
        if b.as_number().is_some_and(Number::is_zero) {
            return Err(Error::ZeroDivision("modulo by zero".into()));
        }
        if let (Some(Number::Integer(p)), Some(Number::Integer(q))) = (a.as_number(), b.as_number())
        {
            let (w, r) = p.div_mod_floor(q);
            return Ok((
                self.number(Number::Integer(w)),
                self.number(Number::Integer(r)),
            ));
        }
        let float = |e: &Expr| matches!(e.as_number(), Some(Number::Float(_)));
        let rat = match b.as_number() {
            Some(n @ Number::Float(_)) => {
                let exact = n.exact_value().ok_or_else(crate::number::too_large)?;
                let exact = self.number(Number::from_big_rational(exact));
                self.div_(a, &exact)
            }
            _ => self.div_(a, b),
        };
        if facts(b).finite() == Some(true) {
            let rv = rat.as_number().expect("a number");
            let t = rv.truncated()?;
            // The floor. A Float quotient may be an integer only by rounding,
            // so that one is corrected with the remainder below.
            let w = if rv.is_negative() && !matches!(rv, Number::Integer(_)) {
                t.sub(&Integer::ONE)
            } else {
                t
            };
            let mut w = self.number(Number::Integer(w));
            let mut r = self.sub_(a, &self.mul_(vec![b.clone(), w.clone()]));
            // r == Float(other): only a Float equals a Float in SymPy
            let bf = match b.as_number().expect("a number") {
                Number::Float(f) => f.clone(),
                n => n.to_float(53),
            };
            if matches!(r.as_number(), Some(Number::Float(f)) if f.mpf() == bf.mpf()) {
                w = self.add_(vec![w, self.one()]);
                r = self.zero();
            }
            if float(a) || float(b) {
                // Float(r): rationals at 15 digits, Floats as they are
                if let Some(n @ (Number::Integer(_) | Number::Rational(_))) = r.as_number() {
                    r = self.number(Number::Float(n.to_float(53)));
                }
            }
            Ok((w, r))
        } else {
            let sign = |e: &Expr| self.func_(Func::Sign, vec![e.clone()]);
            let w = if is_zero_number(a) || sign(a) == sign(b) {
                0
            } else {
                -1
            };
            let r = if w != 0 { b.clone() } else { a.clone() };
            Ok((self.int(w), r))
        }
    }
}

#[cfg(test)]
mod tests;
