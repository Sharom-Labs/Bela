//! The arithmetic of `AccumulationBounds`: `__add__`, `__neg__`,
//! `__sub__`, `__rsub__`, `__mul__`, `__truediv__`, `__rtruediv__` and
//! `__abs__`, and the Python operators that dispatch to them (the bounds
//! have the higher `_op_priority`, so `x + B` is `B.__radd__(x)`).

use super::{bounds, is_accum, is_noo, is_oo, t};
use crate::assume::Fact;
use crate::build::expr_series_support::is_order;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node, Special};

/// Two numbers, at least one a Float, combined as `Float.__add__` and its
/// siblings do (`Float._new`: a zero result is the integer 0, where
/// `Add(0, 0.0)` keeps the Float).
fn float_op(
    c: &Context,
    a: &Expr,
    b: &Expr,
    f: fn(&crate::Number, &crate::Number) -> Option<crate::Number>,
) -> Option<Expr> {
    let (x, y) = (a.as_number()?, b.as_number()?);
    if !(matches!(x, crate::Number::Float(_)) || matches!(y, crate::Number::Float(_))) {
        return None;
    }
    f(x, y).map(|n| c.number(n))
}

impl Context {
    /// `a + b` as Python evaluates it.
    pub fn py_add(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if crate::is_poly_node(a) || crate::is_poly_node(b) {
            return crate::ext::polys::polys().poly_binop(self, '+', a, b);
        }
        // NaN's own operator returns before Expr's reflected-priority
        // dispatch. Bounds on the left still use their unevaluated fallback.
        if matches!(a.node(), Node::Special(Special::NaN)) && is_accum(b) {
            return Ok(a.clone());
        }
        if is_accum(a) {
            self.accum_add(a, b)
        } else if is_accum(b) {
            self.accum_add(b, a)
        } else if let Some(r) = float_op(self, a, b, |x, y| x.add(y)) {
            Ok(r)
        } else {
            Ok(self.add_(vec![a.clone(), b.clone()]))
        }
    }

    /// `a - b` as Python evaluates it.
    pub fn py_sub(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if crate::is_poly_node(a) || crate::is_poly_node(b) {
            return crate::ext::polys::polys().poly_binop(self, '-', a, b);
        }
        if matches!(a.node(), Node::Special(Special::NaN)) && is_accum(b) {
            return Ok(a.clone());
        }
        if is_accum(a) {
            self.accum_sub(a, b)
        } else if is_accum(b) {
            // __rsub__: self.__neg__() + other
            let n = self.accum_neg(b)?;
            self.py_add(&n, a)
        } else if let Some(r) = float_op(self, a, b, |x, y| x.add(&y.neg())) {
            Ok(r)
        } else {
            Ok(self.sub_(a, b))
        }
    }

    /// `a * b` as Python evaluates it.
    pub fn py_mul(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        // A nonzero Float times a commuting, native Symbol is already in
        // flattened coefficient-times-factor form. This is a common inner
        // operation for a numeric matrix times a symbolic vector.
        let (coefficient, factor) = if matches!(a.node(), Node::Number(crate::Number::Float(_))) {
            (a, b)
        } else {
            (b, a)
        };
        if let Node::Number(crate::Number::Float(f)) = coefficient.node()
            && !f.is_zero()
            && matches!(factor.node(), Node::Symbol(s) if s.subclass().is_none())
            && !factor.has_opaque()
            && !factor.maybe_nc()
        {
            return Ok(self.raw_mul(vec![coefficient.clone(), factor.clone()]));
        }
        // NaN's own left-hand operator returns before the other operand's
        // scalar/Boolean/array protocol (the reflected order still matters).
        if matches!(a.node(), Node::Special(Special::NaN)) {
            return Ok(a.clone());
        }
        if [a, b]
            .iter()
            .any(|e| matches!(e.node(), Node::Special(s) if s.is_boolean()))
        {
            return Err(crate::Error::Type(
                "BooleanAtom not allowed in this context.".into(),
            ));
        }
        for (value, other, reflected) in [(a, b, false), (b, a, true)] {
            if let Node::Opaque(class, _) = value.node()
                && !class.is_expr()
                && let Some(result) = class.def().multiply(value, other, reflected)
            {
                return result;
            }
        }
        if crate::is_poly_node(a) || crate::is_poly_node(b) {
            return crate::ext::polys::polys().poly_binop(self, '*', a, b);
        }
        if is_accum(a) {
            self.accum_mul(a, b)
        } else if is_accum(b) {
            self.accum_mul(b, a)
        } else if let Some(r) = float_op(self, a, b, |x, y| x.mul(y)) {
            Ok(r)
        } else {
            Ok(self.mul_(vec![a.clone(), b.clone()]))
        }
    }

    /// `a / b` as Python evaluates it.
    pub fn py_div(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        // NaN.__truediv__ returns before Expr constructs the reciprocal.
        // This applies to sums containing bounds too: evaluating their
        // inverse first can raise, although NaN's own operator never does.
        if matches!(a.node(), Node::Special(Special::NaN)) && crate::build::logic::is_expr(b) {
            return Ok(a.clone());
        }
        if is_accum(a) {
            self.accum_div(a, b)
        } else if is_accum(b) {
            self.accum_rdiv(b, a)
        } else {
            Ok(self.div_(a, b))
        }
    }

    /// `-a` as Python evaluates it.
    pub fn py_neg(&self, a: &Expr) -> Result<Expr> {
        if let Node::Opaque(class, _) = a.node()
            && !class.is_expr()
        {
            return class.def().negate(a).unwrap_or_else(|| {
                Err(crate::Error::Type(format!(
                    "bad operand type for unary -: '{}'",
                    class.name()
                )))
            });
        }
        if matches!(a.node(), Node::Special(s) if s.is_boolean()) {
            return Err(crate::Error::Type(format!(
                "bad operand type for unary -: '{}'",
                crate::order::class_name(a)
            )));
        }
        if is_accum(a) {
            self.accum_neg(a)
        } else {
            Ok(self.neg_(a))
        }
    }

    /// `AccumBounds.__add__(other)`.
    pub fn accum_add(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        if is_accum(other) {
            let (olo, ohi) = bounds(other);
            return self.accum_new(
                &self.add_(vec![lo.clone(), olo.clone()]),
                &self.add_(vec![hi.clone(), ohi.clone()]),
            );
        }
        if (is_oo(other) && is_noo(lo)) || (is_noo(other) && is_oo(hi)) {
            return Ok(self.accum_all());
        }
        if t(other, Fact::ExtendedReal) {
            let plus = |b: &Expr| self.add_(vec![b.clone(), other.clone()]);
            return if is_noo(lo) && is_oo(hi) {
                Ok(self.accum_all())
            } else if is_noo(lo) {
                self.accum_new(&self.neg_oo(), &plus(hi))
            } else if is_oo(hi) {
                self.accum_new(&plus(lo), &self.oo())
            } else {
                self.accum_new(&plus(lo), &plus(hi))
            };
        }
        self.add_unevaluated(vec![s.clone(), other.clone()])
    }

    /// `AccumBounds.__neg__()`.
    pub fn accum_neg(&self, s: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        self.accum_new(&self.neg_(hi), &self.neg_(lo))
    }

    /// `AccumBounds.__sub__(other)`.
    pub fn accum_sub(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        if is_accum(other) {
            let (olo, ohi) = bounds(other);
            return self.accum_new(
                &self.add_(vec![lo.clone(), self.neg_(ohi)]),
                &self.add_(vec![hi.clone(), self.neg_(olo)]),
            );
        }
        if (is_noo(other) && is_noo(lo)) || (is_oo(other) && is_oo(hi)) {
            return Ok(self.accum_all());
        }
        if t(other, Fact::ExtendedReal) {
            let minus = |b: &Expr| self.add_(vec![b.clone(), self.neg_(other)]);
            return if is_noo(lo) && is_oo(hi) {
                Ok(self.accum_all())
            } else if is_noo(lo) {
                self.accum_new(&self.neg_oo(), &minus(hi))
            } else if is_oo(hi) {
                self.accum_new(&minus(lo), &self.oo())
            } else {
                self.accum_new(&minus(lo), &minus(hi))
            };
        }
        self.add_unevaluated(vec![s.clone(), self.neg_(other)])
    }

    /// `AccumBounds.__mul__(other)` (and `__rmul__`).
    pub fn accum_mul(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        // These bounds are real, not a universal complex set. In particular,
        // multiplying them by I cannot erase I: 1 in the original bounds
        // maps to I, which no real AccumBounds contains. Keep the existing
        // zero convention, but do not assume an unknown scalar is real.
        if is_noo(lo) && is_oo(hi) && t(other, Fact::ExtendedReal) {
            return Ok(s.clone());
        }
        if is_accum(other) {
            let (olo, ohi) = bounds(other);
            if is_noo(olo) && is_oo(ohi) {
                return Ok(other.clone());
            }
            let mut v: Vec<Expr> = vec![];
            for a in [lo, hi] {
                let vi = self.accum_mul(other, a)?;
                if vi.args().is_empty() {
                    v.push(vi);
                } else {
                    v.extend(crate::order::sympy_args(&vi));
                }
            }
            v.dedup();
            return self.accum_new(&self.min_of(v.clone()), &self.max_of(v));
        }
        if is_oo(other) || is_noo(other) {
            let (at_lo, at_hi) = if is_oo(other) {
                ((self.zero(), self.oo()), (self.neg_oo(), self.zero()))
            } else {
                ((self.neg_oo(), self.zero()), (self.zero(), self.oo()))
            };
            if t(lo, Fact::Zero) {
                return self.accum_new(&at_lo.0, &at_lo.1);
            }
            if t(hi, Fact::Zero) {
                return self.accum_new(&at_hi.0, &at_hi.1);
            }
        }
        if t(other, Fact::ExtendedReal) {
            if t(other, Fact::Zero) {
                if is_oo(hi) {
                    return self.accum_new(&self.zero(), &self.oo());
                }
                if is_noo(lo) {
                    return self.accum_new(&self.neg_oo(), &self.zero());
                }
                return Ok(self.zero());
            }
            let times = |b: &Expr| self.mul_(vec![b.clone(), other.clone()]);
            if t(other, Fact::ExtendedPositive) {
                return self.accum_new(&times(lo), &times(hi));
            }
            if t(other, Fact::ExtendedNegative) {
                return self.accum_new(&times(hi), &times(lo));
            }
        }
        if is_order(other) {
            return Ok(other.clone());
        }
        self.mul_unevaluated(vec![s.clone(), other.clone()])
    }

    /// `AccumBounds.__truediv__(other)`.
    pub fn accum_div(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        let all = || Ok(self.accum_all());
        if is_accum(other) {
            let (olo, ohi) = bounds(other);
            if t(olo, Fact::Positive) || t(ohi, Fact::Negative) {
                let inv =
                    self.accum_new(&self.div_(&self.one(), ohi), &self.div_(&self.one(), olo))?;
                return self.py_mul(s, &inv);
            }
            if t(lo, Fact::ExtendedNonpositive)
                && t(hi, Fact::ExtendedNonnegative)
                && t(olo, Fact::ExtendedNonpositive)
                && t(ohi, Fact::ExtendedNonnegative)
            {
                if t(lo, Fact::Zero) && t(olo, Fact::Zero) {
                    return self.accum_new(&self.zero(), &self.oo());
                }
                if t(hi, Fact::Zero) && t(olo, Fact::Zero) {
                    return self.accum_new(&self.neg_oo(), &self.zero());
                }
                return all();
            }
            if t(hi, Fact::ExtendedNegative) {
                if t(olo, Fact::ExtendedNegative) {
                    if t(ohi, Fact::Zero) {
                        return self.accum_new(&self.div_(hi, olo), &self.oo());
                    }
                    if t(ohi, Fact::ExtendedPositive) {
                        return all();
                    }
                }
                if t(olo, Fact::Zero) && t(ohi, Fact::ExtendedPositive) {
                    return self.accum_new(&self.neg_oo(), &self.div_(hi, ohi));
                }
            }
            if t(lo, Fact::ExtendedPositive) {
                if t(olo, Fact::ExtendedNegative) {
                    if t(ohi, Fact::Zero) {
                        return self.accum_new(&self.neg_oo(), &self.div_(lo, olo));
                    }
                    if t(ohi, Fact::ExtendedPositive) {
                        return all();
                    }
                }
                if t(olo, Fact::Zero) && t(ohi, Fact::ExtendedPositive) {
                    return self.accum_new(&self.div_(lo, ohi), &self.oo());
                }
            }
        } else if t(other, Fact::ExtendedReal) {
            if is_oo(other) || is_noo(other) {
                if is_noo(lo) && is_oo(hi) {
                    return all();
                }
                let zero = self.zero();
                if is_oo(hi) {
                    return self.accum_new(
                        &self.min_of(vec![zero.clone(), other.clone()]),
                        &self.max_of(vec![zero, other.clone()]),
                    );
                }
                if is_noo(lo) {
                    let n = self.neg_(other);
                    return self.accum_new(
                        &self.min_of(vec![zero.clone(), n.clone()]),
                        &self.max_of(vec![zero, n]),
                    );
                }
            }
            if t(other, Fact::ExtendedPositive) {
                return self.accum_new(&self.div_(lo, other), &self.div_(hi, other));
            }
            if t(other, Fact::ExtendedNegative) {
                return self.accum_new(&self.div_(hi, other), &self.div_(lo, other));
            }
        }
        let inv = self.py_div(&self.one(), other)?;
        if matches!(inv.node(), Node::Special(Special::ComplexInfinity)) {
            self.mul_unevaluated(vec![s.clone(), inv])
        } else {
            Ok(self.mul_(vec![s.clone(), inv]))
        }
    }

    /// `AccumBounds.__rtruediv__(other)`: `other / s`.
    pub fn accum_rdiv(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        if t(other, Fact::ExtendedReal) {
            if t(other, Fact::Zero) {
                return Ok(self.zero());
            }
            let times_inv = |b: &Expr| self.mul_(vec![other.clone(), self.div_(&self.one(), b)]);
            if t(lo, Fact::ExtendedNonpositive) && t(hi, Fact::ExtendedNonnegative) {
                let pos = t(other, Fact::ExtendedPositive);
                let neg = t(other, Fact::ExtendedNegative);
                if t(lo, Fact::Zero) {
                    if pos {
                        return self.accum_new(&times_inv(hi), &self.oo());
                    }
                    if neg {
                        return self.accum_new(&self.neg_oo(), &times_inv(hi));
                    }
                }
                if t(hi, Fact::Zero) {
                    if pos {
                        return self.accum_new(&self.neg_oo(), &times_inv(lo));
                    }
                    if neg {
                        return self.accum_new(&times_inv(lo), &self.oo());
                    }
                }
                return Ok(self.accum_all());
            }
            let (a, b) = (self.div_(other, lo), self.div_(other, hi));
            return self.accum_new(
                &self.min_of(vec![a.clone(), b.clone()]),
                &self.max_of(vec![a, b]),
            );
        }
        let inv = self.accum_rdiv(s, &self.one())?;
        self.mul_unevaluated(vec![other.clone(), inv])
    }

    /// `AccumBounds.__abs__()`.
    pub fn accum_abs(&self, s: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        if t(hi, Fact::ExtendedNegative) {
            return self.accum_neg(s);
        }
        if t(lo, Fact::ExtendedNegative) {
            let a = self.func_(Func::Abs, vec![lo.clone()]);
            return self.accum_new(&self.zero(), &self.max_of(vec![a, hi.clone()]));
        }
        Ok(s.clone())
    }
}
