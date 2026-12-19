//! Coefficient arithmetic with an instance of a user subclass of SymPy's
//! `Number` ([`Coeff::Foreign`], PyTorch's `int_oo`), as SymPy's number
//! classes define it. `Add.flatten` and `Mul.flatten` accumulate their
//! coefficient with Python's `coeff += o` and `coeff *= o`, so:
//!
//! - with the user number on the left, its own operator decides (Python's
//!   dispatch: its `__add__`, then the other operand's `__radd__`);
//! - with a native number on the left, that number's method decides:
//!   `Float.__add__` adds `other._as_mpf_op(prec)`; `oo` and `-oo` absorb
//!   any number (`Infinity.__add__`) or take its sign (`__mul__`); `nan`
//!   stays; `Integer.__add__` and `Rational.__add__` read `p` and `q` of a
//!   `Rational` subclass, and otherwise reach `Expr.__add__`, whose
//!   `call_highest_priority` gives the operation to the user number's
//!   `__radd__` when its `_op_priority` is higher than 10. (Otherwise
//!   `Add(self, other)` is the user number for the identity `self`, and
//!   for any other number flattens to the same addition without end.)
//!
//! Host failures are deferred, as other construction errors are, and the
//! coefficient becomes nan.

use super::num::Coeff;
use crate::expr::Expr;
use crate::number::{Number, RND};
use crate::opaque::{NumOp, number_class};
use bela_mp::Mpf;

/// `Expr._op_priority`, which every native number has.
const EXPR_PRIORITY: f64 = 10.0;

fn host(result: Option<crate::Result<Expr>>, what: &str) -> Coeff {
    match result {
        Some(Ok(e)) => Coeff::from_host(e),
        Some(Err(err)) => {
            super::defer_error(err);
            Coeff::NaN
        }
        None => {
            super::defer_error(crate::Error::Unsupported(format!(
                "a Number subclass without host {what}"
            )));
            Coeff::NaN
        }
    }
}

/// `e._as_mpf_val(prec)`: nan when it fails (the error deferred).
pub fn as_mpf_val(e: &Expr, prec: i64) -> Mpf {
    let r = match number_class(e) {
        Some(c) => c.def().as_mpf_val(e, prec),
        // What a user number's arithmetic returned that is no number
        // bela knows: its value, as evalf finds it.
        None => e.context().as_mpf_val(e, prec).map(Ok),
    };
    match r {
        Some(Ok(m)) => m,
        Some(Err(err)) => {
            super::defer_error(err);
            Mpf::nan()
        }
        None => {
            super::defer_error(crate::Error::NotImplemented(format!(
                "{} needs ._as_mpf_val() method",
                crate::display::to_str(e)
            )));
            Mpf::nan()
        }
    }
}

/// `-e`: the class's `__neg__`.
pub(crate) fn neg(e: &Expr) -> Coeff {
    match number_class(e) {
        Some(c) => host(c.def().negate(e), "negation"),
        None => Coeff::from_host(e.context().neg_(e)),
    }
}

/// `a + b` or `a * b`, where `a` or `b` is [`Coeff::Foreign`].
pub(crate) fn op(a: &Coeff, b: &Coeff, op: NumOp) -> Coeff {
    match (a, b) {
        (Coeff::Foreign(x), _) => {
            let ctx = x.context();
            let y = b.expr(&ctx);
            match number_class(x) {
                Some(c) => host(c.def().number_op(x, &y, op), "arithmetic"),
                None => Coeff::from_host(match op {
                    NumOp::Add => ctx.add_(vec![x.clone(), y]),
                    NumOp::Mul => ctx.mul_(vec![x.clone(), y]),
                }),
            }
        }
        (_, Coeff::Foreign(y)) => native_left(a, b, y, op),
        _ => unreachable!("no user number"),
    }
}

/// `a.__add__(b)` (or `__mul__`) of a native number `a` and a user one.
fn native_left(a: &Coeff, b: &Coeff, y: &Expr, op: NumOp) -> Coeff {
    match a {
        Coeff::NaN => Coeff::NaN,
        // `Infinity.__add__`: any other number (not `-oo` or nan) is
        // absorbed. `Infinity.__mul__`: nan for zero, else by sign.
        Coeff::Inf | Coeff::NegInf => match op {
            NumOp::Add => a.clone(),
            NumOp::Mul if b.is_zero() => Coeff::NaN,
            NumOp::Mul if b.is_positive() == (*a == Coeff::Inf) => Coeff::Inf,
            NumOp::Mul => Coeff::NegInf,
        },
        // zoo is no Number: `Expr.__add__`.
        Coeff::Zoo => reflected(a, y, op),
        // `Float.__add__`: `other._as_mpf_op(self._prec)`.
        Coeff::Num(Number::Float(f)) => {
            let (rhs, prec) = b.as_mpf_op(f.prec());
            let m = match op {
                NumOp::Add => bela_mp::mpf::mpf_add(f.mpf(), &rhs, prec, RND),
                NumOp::Mul => bela_mp::mpf::mpf_mul(f.mpf(), &rhs, prec, RND),
            };
            Coeff::from_mpf(m, prec)
        }
        Coeff::Num(n) => {
            // `Integer.__add__`/`Rational.__add__` with a `Rational`
            // subclass: `other.p` and `other.q`.
            if let Some(v) = number_class(y).and_then(|c| c.def().rational_value(y)) {
                return Coeff::from_number(match op {
                    NumOp::Add => n.add(&v),
                    NumOp::Mul => n.mul(&v),
                });
            }
            reflected(a, y, op)
        }
        Coeff::Foreign(_) => unreachable!("a native number"),
    }
}

/// `Expr.__add__(a, y)` (or `__mul__`): `y.__radd__(a)` when `y` has the
/// higher `_op_priority`.
fn reflected(a: &Coeff, y: &Expr, op: NumOp) -> Coeff {
    let ctx = y.context();
    let Some(c) = number_class(y) else {
        let x = a.expr(&ctx);
        return Coeff::from_host(match op {
            NumOp::Add => ctx.add_(vec![x, y.clone()]),
            NumOp::Mul => ctx.mul_(vec![x, y.clone()]),
        });
    };
    if c.def().op_priority() > EXPR_PRIORITY {
        return host(c.def().reflected_op(y, &a.expr(&ctx), op), "arithmetic");
    }
    // `Add(self, other)`: `AssocOp.__new__` drops the identity (0 for a
    // sum, 1 for a product); otherwise it flattens to this same addition
    // again.
    if match op {
        NumOp::Add => a.is_exact_zero(),
        NumOp::Mul => a.is_one(),
    } {
        return Coeff::Foreign(y.clone());
    }
    super::defer_error(crate::Error::Recursion(
        "maximum recursion depth exceeded".into(),
    ));
    Coeff::NaN
}
