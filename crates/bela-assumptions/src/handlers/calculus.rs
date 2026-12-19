//! `handlers/calculus.py`: the handlers of `Q.finite`, `Q.infinite`,
//! `Q.positive_infinite` and `Q.negative_infinite`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Next, Step, Value, unknown, yes};
use crate::Result;
use crate::ask::{Asker, is_true};
use crate::assume::Fact;
use crate::expr::{Compound, Expr, Func};
use crate::predicate::Pred;

/// `(abs(e) <op> 1) == True`.
fn abs_cmp(a: &Asker, e: &Expr, k: Compound) -> Result<bool> {
    let c = a.ctx;
    let r = c.relational(k, &c.func_(Func::Abs, vec![e.clone()]), &c.int(1))?;
    Ok(is_true(&r))
}

/// Both finiteness and complex membership of the exponential depend on
/// its argument. The finite boundary limit at negative infinity is zero.
pub(super) fn exp_finite(a: &Asker, arg: &Expr, output: Pred) -> Result<Step> {
    if a.askp(output, arg)? == Some(true) || a.askp(Pred::NegativeInfinite, arg)? == Some(true) {
        return yes(true);
    }
    if a.askp(Pred::PositiveInfinite, arg)? == Some(true) {
        return yes(false);
    }
    unknown()
}

pub(super) fn log_finite(a: &Asker, args: &[Expr]) -> Result<Step> {
    let [arg] = args else { return unknown() };
    if a.askp(Pred::Infinite, arg)? == Some(true) {
        return yes(false);
    }
    match a.askp(Pred::Zero, arg)? {
        Some(true) => yes(false),
        Some(false) if a.askp(Pred::Complex, arg)? == Some(true) => yes(true),
        _ => unknown(),
    }
}

/// A finite complex input gives a finite value for these entire functions
/// and the real/imaginary projections. No fact on a plain symbol excludes
/// infinity, so do not assume a finite input.
pub(super) fn finite_on_complex(a: &Asker, arg: &Expr) -> Result<Step> {
    if a.askp(Pred::Complex, arg)? == Some(true) {
        yes(true)
    } else {
        unknown()
    }
}

/// `FinitePredicate`'s handlers.
pub fn finite(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "Symbol" => {
            if let Some(v) = crate::assume::ask(e, Fact::Finite) {
                return yes(v);
            }
            let q = a.q(Pred::Finite, e);
            if a.ctx.conjuncts(&a.assumptions).contains(&q) {
                return yes(true);
            }
            unknown()
        }
        // A sum is finite when all terms are; with infinite terms of one
        // sign it is infinite; otherwise unknown.
        "Add" => {
            let mut sign: Option<Option<bool>> = None; // None: no sign yet (-1)
            let mut result = Some(true);
            for arg in crate::order::sympy_args(e) {
                let bounded = a.askp(Pred::Finite, &arg)?;
                if bounded == Some(true) {
                    continue;
                }
                let s = a.askp(Pred::ExtendedPositive, &arg)?;
                // more than one sign, or an unknown sign and an unknown
                // boundedness or an earlier unknown sign: unknown
                let differs = matches!(sign, Some(prev) if prev != s);
                let unknown_sign = s.is_none() && (bounded.is_none() || sign == Some(None));
                if differs || unknown_sign {
                    return unknown();
                }
                sign = Some(s);
                // once False, do not change
                if result != Some(false) {
                    result = bounded;
                }
            }
            Ok(Value(result))
        }
        // A product is finite when all factors are; an infinite factor
        // makes it infinite unless another may be zero.
        "Mul" => {
            let mut result = Some(true);
            let mut possible_zero = false;
            for arg in crate::order::sympy_args(e) {
                let bounded = a.askp(Pred::Finite, &arg)?;
                match bounded {
                    Some(true) => {
                        if a.askp(Pred::Zero, &arg)? != Some(false) {
                            if result == Some(false) {
                                return unknown();
                            }
                            possible_zero = true;
                        }
                    }
                    None => {
                        if result.is_none() {
                            return unknown();
                        }
                        if a.askp(Pred::ExtendedNonZero, &arg)?.is_none() {
                            return unknown();
                        }
                        if result != Some(false) {
                            result = None;
                        }
                    }
                    Some(false) => {
                        if possible_zero {
                            return unknown();
                        }
                        result = Some(false);
                    }
                }
            }
            Ok(Value(result))
        }
        "Pow" => {
            let (b, x) = (&args[0], &args[1]);
            let base_bounded = a.askp(Pred::Finite, b)?;
            let exp_bounded = a.askp(Pred::Finite, x)?;
            if base_bounded.is_none() && exp_bounded.is_none() {
                return unknown();
            }
            // An infinite base to a positive power is infinite, to a
            // negative one zero (1/oo = 0, zoo**-2 = 0).
            if base_bounded == Some(false) {
                if a.askp(Pred::ExtendedPositive, x)? == Some(true) {
                    return yes(false);
                }
                // (Not finite may also be nan, and nan**-1 is nan.)
                if a.askp(Pred::ExtendedNegative, x)? == Some(true)
                    && a.askp(Pred::Infinite, b)? == Some(true)
                {
                    return yes(true);
                }
            }
            if base_bounded == Some(true) && exp_bounded == Some(true) {
                let is_base_zero = a.askp(Pred::Zero, b)?;
                if is_base_zero == Some(true) && a.askp(Pred::Negative, x)? == Some(true) {
                    return yes(false);
                }
                // 0**x is finite only for Re(x) > 0 or x = 0 (0**I and
                // 0**(-1 + I) are nan): settle a possibly zero base only
                // for a nonnegative real exponent.
                if is_base_zero == Some(false) || a.askp(Pred::NonNegative, x)? == Some(true) {
                    return yes(true);
                }
                return unknown();
            }
            if abs_cmp(a, b, Compound::LessThan)?
                && a.askp(Pred::ExtendedPositive, x)? == Some(true)
            {
                return yes(true);
            }
            if abs_cmp(a, b, Compound::GreaterThan)?
                && a.askp(Pred::ExtendedNegative, x)? == Some(true)
            {
                return yes(true);
            }
            // 2**oo is infinite but 2**-oo = 0.
            if abs_cmp(a, b, Compound::GreaterThan)?
                && exp_bounded == Some(false)
                && a.askp(Pred::ExtendedNegative, x)? == Some(false)
            {
                return yes(false);
            }
            unknown()
        }
        "exp" => exp_finite(a, &args[0], Pred::Finite),
        "log" => log_finite(a, args),
        "cos" | "sin" | "re" => finite_on_complex(a, &args[0]),
        "im" if a.askp(Pred::ExtendedReal, &args[0])? == Some(true) => yes(true),
        "im" => finite_on_complex(a, &args[0]),
        "Number" | "Pi" | "Exp1" | "GoldenRatio" | "TribonacciConstant" | "ImaginaryUnit"
        | "sign" => yes(true),
        "ComplexInfinity" | "Infinity" | "NegativeInfinity" => yes(false),
        "NaN" => unknown(),
        _ => Ok(Next),
    }
}

/// `InfinitePredicate`'s handler.
pub fn infinite(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        "Expr" => {
            let q = a.q(Pred::Finite, e);
            Ok(Value(a.eval_ask(&q)?.map(|v| !v)))
        }
        _ => Ok(Next),
    }
}

/// `PositiveInfinitePredicate`'s handlers.
pub fn positive_infinite(cls: &str) -> Result<Step> {
    match cls {
        "Infinity" => yes(true),
        "NegativeInfinity" | "ComplexInfinity" => yes(false),
        _ => Ok(Next),
    }
}

/// `NegativeInfinitePredicate`'s handlers.
pub fn negative_infinite(cls: &str) -> Result<Step> {
    match cls {
        "NegativeInfinity" => yes(true),
        "Infinity" | "ComplexInfinity" => yes(false),
        _ => Ok(Next),
    }
}
