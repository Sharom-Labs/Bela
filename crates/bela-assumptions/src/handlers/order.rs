//! `handlers/order.py`: the handlers of the sign predicates (`Q.positive`,
//! `Q.negative`, `Q.zero`, `Q.nonzero`, `Q.nonpositive`, `Q.nonnegative`
//! and the extended ones).
//!
//! SymPy also has handlers for `Trace`, `Determinant` and `MatrixElement`,
//! which bela doesn't have yet.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::ntheory::old_fact;
use super::numeric::{evalf2, number_sign, sign_of, significant};
use super::{Next, Step, Value, unknown, yes};
use crate::Result;
use crate::ask::Asker;
use crate::assume::{Fact, fuzzy_and, fuzzy_not, fuzzy_or, is_number};
use crate::expr::{Expr, Special};
use crate::predicate::Pred;
use bela_core::ext::certified_sign::{certified_ordering, untrusted_evaluation};

/// `NegativePredicate`'s handlers.
pub fn negative(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        // Positive + Positive -> Positive, Negative + Negative -> Negative
        "Add" => {
            if is_number(e) {
                return Ok(Value(number_sign(a.ctx, e, false)?));
            }
            let r = a.askp(Pred::Real, e)?;
            if r != Some(true) {
                return Ok(Value(r));
            }
            let margs = crate::order::sympy_args(e);
            let mut nonpos = 0;
            for arg in &margs {
                if a.askp(Pred::Negative, arg)? != Some(true) {
                    if a.askp(Pred::Positive, arg)? == Some(false) {
                        nonpos += 1;
                    } else {
                        return unknown();
                    }
                }
            }
            if nonpos < margs.len() {
                return yes(true);
            }
            unknown()
        }
        "Mul" => {
            if is_number(e) {
                return Ok(Value(number_sign(a.ctx, e, false)?));
            }
            let mut result = None;
            for arg in crate::order::sympy_args(e) {
                if result.is_none() {
                    result = Some(false);
                }
                if a.askp(Pred::Negative, &arg)? == Some(true) {
                    result = result.map(|v| !v);
                } else if a.askp(Pred::Positive, &arg)? == Some(true) {
                } else {
                    return unknown();
                }
            }
            Ok(Value(result))
        }
        // Real ** Even -> NonNegative; Real ** Odd -> same as base;
        // NonNegative ** Positive -> NonNegative
        "Pow" => {
            if is_number(e) {
                return Ok(Value(number_sign(a.ctx, e, false)?));
            }
            let (b, x) = (&args[0], &args[1]);
            if a.askp(Pred::Real, b)? == Some(true) {
                if a.askp(Pred::Positive, b)? == Some(true) && a.askp(Pred::Real, x)? == Some(true)
                {
                    return yes(false);
                }
                if a.askp(Pred::Even, x)? == Some(true) {
                    return yes(false);
                }
                if a.askp(Pred::Odd, x)? == Some(true) {
                    return Ok(Value(a.askp(Pred::Negative, b)?));
                }
            }
            unknown()
        }
        "Abs" | "ImaginaryUnit" => yes(false),
        "exp" => {
            if a.askp(Pred::Real, &args[0])? == Some(true) {
                return yes(false);
            }
            Ok(Next)
        }
        "Expr" => old_fact(e, Fact::Negative),
        "Basic" => {
            if is_number(e) {
                return Ok(Value(number_sign(a.ctx, e, false)?));
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// `NonNegativePredicate`'s handlers.
pub fn nonnegative(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        "Abs" => Ok(Value(a.askp(Pred::Finite, &e.args()[0])?)),
        "Expr" => old_fact(e, Fact::Nonnegative),
        "Basic" => {
            if is_number(e) {
                let notnegative = fuzzy_not(number_sign(a.ctx, e, false)?);
                if notnegative == Some(true) {
                    return Ok(Value(a.askp(Pred::Real, e)?));
                }
                return Ok(Value(notnegative));
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// `NonZeroPredicate`'s handlers.
pub fn nonzero(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "Add" => {
            let margs = crate::order::sympy_args(e);
            let mut all_pos = true;
            for x in &margs {
                if a.askp(Pred::Positive, x)? != Some(true) {
                    all_pos = false;
                    break;
                }
            }
            if all_pos {
                return yes(true);
            }
            for x in &margs {
                if a.askp(Pred::Negative, x)? != Some(true) {
                    return unknown();
                }
            }
            yes(true)
        }
        "Mul" => {
            let margs = crate::order::sympy_args(e);
            let mut all = true;
            for arg in &margs {
                if a.askp(Pred::NonZero, arg)? != Some(true) {
                    all = false;
                    break;
                }
            }
            if all {
                return yes(true);
            }
            // A factor that isn't real and nonzero decides nothing: I*I is
            // -1. The product is zero, or not real, or it is real and no
            // factor is zero.
            if a.askp(Pred::Zero, e)? == Some(true) || a.askp(Pred::Finite, e)? == Some(false) {
                return yes(false);
            }
            let real = a.askp(Pred::Real, e)?;
            if real != Some(true) {
                return Ok(Value(real));
            }
            for arg in &margs {
                // An imaginary number isn't zero.
                if a.askp(Pred::Zero, arg)? != Some(false)
                    && a.askp(Pred::Imaginary, arg)? != Some(true)
                {
                    return unknown();
                }
            }
            yes(true)
        }
        "Pow" => {
            let (b, x) = (&args[0], &args[1]);
            // Includes SymPy's 0**0 == 1 convention. Do this before asking
            // about reality: handlers may otherwise miss a zero exponent.
            if a.askp(Pred::Zero, x)? == Some(true) {
                return yes(true);
            }
            if a.askp(Pred::Zero, b)? == Some(true)
                && (a.askp(Pred::Positive, x)? == Some(true)
                    || a.askp(Pred::Negative, x)? == Some(true))
            {
                return yes(false);
            }
            // Q.nonzero means FINITE REAL and nonzero, not merely != 0.
            // For finite z != 0 and finite w, exp(w*Log(z)) != 0. The
            // separate real qualification is essential, including for
            // complex bases. Infinite exponents can instead give zero.
            let real = a.askp(Pred::Real, e)?;
            if real == Some(false) {
                return yes(false);
            }
            // These are SUFFICIENT domain hypotheses, not a biconditional:
            // failure to prove them does not prove the result is zero/nonreal.
            // E.g. oo**x under real(x) includes x=0 (1) and x=1 (oo).
            if fuzzy_not(a.askp(Pred::Zero, b)?) == Some(true)
                && a.askp(Pred::Finite, b)? == Some(true)
                && a.askp(Pred::Finite, x)? == Some(true)
            {
                return Ok(Value(real));
            }
            unknown()
        }
        "Abs" => Ok(Value(fuzzy_and([
            a.askp(Pred::Finite, &args[0])?,
            fuzzy_not(a.askp(Pred::Zero, &args[0])?),
        ]))),
        "NaN" => unknown(),
        "Expr" => old_fact(e, Fact::Nonzero),
        "Basic" => {
            if a.ask_plain(&a.q(Pred::Real, e))? == Some(false) {
                return yes(false);
            }
            if is_number(e) {
                // if there are no symbols just evalf
                let Some(i) = evalf2(a.ctx, e) else {
                    return unknown();
                };
                let (re, im) = a.ctx.as_real_imag_pub(&i)?;
                let nonz = |x: &Expr| -> Option<bool> {
                    if significant(x) {
                        sign_of(x).map(|s| s != std::cmp::Ordering::Equal)
                    } else {
                        None
                    }
                };
                let verdict = fuzzy_or([nonz(&re), nonz(&im)]);
                let rounded = |x: &Expr| untrusted_evaluation(e, x);
                if verdict == Some(false) && (rounded(&i) || rounded(&re) || rounded(&im)) {
                    // A rounded zero proves nothing; a certified sign does.
                    return match certified_ordering(e) {
                        Some(_) => yes(true),
                        None => unknown(),
                    };
                }
                return Ok(Value(verdict));
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// `ZeroPredicate`'s handlers.
pub fn zero(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        // TODO: This should be deducible from the nonzero handler
        // A product is zero when a factor is zero and the others are
        // finite; 0*oo is nan, which is not zero.
        "Mul" => {
            let margs = crate::order::sympy_args(e);
            let mut zeros = vec![];
            for arg in &margs {
                zeros.push(a.askp(Pred::Zero, arg)?);
            }
            if !zeros.contains(&Some(true)) {
                return Ok(Value(fuzzy_or(zeros)));
            }
            let mut all_finite = true;
            for (arg, z) in margs.iter().zip(&zeros) {
                if *z == Some(true) {
                    continue;
                }
                match a.askp(Pred::Finite, arg)? {
                    Some(true) => {}
                    Some(false) => return yes(false),
                    None => all_finite = false,
                }
            }
            if all_finite { yes(true) } else { unknown() }
        }
        "Expr" => old_fact(e, Fact::Zero),
        "Basic" => {
            let nz = fuzzy_not(a.askp(Pred::NonZero, e)?);
            if nz == Some(false) {
                return yes(false);
            }
            let r = a.askp(Pred::Real, e)?;
            Ok(Value(fuzzy_and([nz, r])))
        }
        _ => Ok(Next),
    }
}

/// `NonPositivePredicate`'s handlers.
pub fn nonpositive(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        "Expr" => old_fact(e, Fact::Nonpositive),
        "Basic" => {
            if is_number(e) {
                let notpositive = fuzzy_not(number_sign(a.ctx, e, true)?);
                if notpositive == Some(true) {
                    return Ok(Value(a.askp(Pred::Real, e)?));
                }
                return Ok(Value(notpositive));
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// `exp/(I*pi)` for the handlers of `exp` and `Pow`.
pub fn over_i_pi(a: &Asker, x: &Expr) -> Expr {
    let c = a.ctx;
    let ipi = c.mul_(vec![
        c.special(Special::ImaginaryUnit),
        c.special(Special::Pi),
    ]);
    c.div_(x, &ipi)
}

/// `Q.positive(exp(x))`, in either of its forms (`exp(x)`, `E**x`).
pub(super) fn positive_exp(a: &Asker, x: &Expr) -> Result<Step> {
    if a.askp(Pred::Real, x)? == Some(true) {
        return yes(true);
    }
    // exp(2*k*I*pi) = 1, whether or not the exponent may be zero (0 is not
    // imaginary).
    let even = a.askp(Pred::Even, &over_i_pi(a, x))?;
    if even == Some(true) || a.askp(Pred::Imaginary, x)? == Some(true) {
        return Ok(Value(even));
    }
    unknown()
}

/// `PositivePredicate`'s handlers.
pub fn positive(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let c = a.ctx;
    match cls {
        "Mul" => {
            if is_number(e) {
                return Ok(Value(number_sign(c, e, true)?));
            }
            let mut result = true;
            for arg in crate::order::sympy_args(e) {
                if a.askp(Pred::Positive, &arg)? == Some(true) {
                    continue;
                } else if a.askp(Pred::Negative, &arg)? == Some(true) {
                    result = !result;
                } else {
                    return unknown();
                }
            }
            yes(result)
        }
        "Add" => {
            if is_number(e) {
                return Ok(Value(number_sign(c, e, true)?));
            }
            let r = a.askp(Pred::Real, e)?;
            if r != Some(true) {
                return Ok(Value(r));
            }
            let margs = crate::order::sympy_args(e);
            let mut nonneg = 0;
            for arg in &margs {
                if a.askp(Pred::Positive, arg)? != Some(true) {
                    if a.askp(Pred::Negative, arg)? == Some(false) {
                        nonneg += 1;
                    } else {
                        return unknown();
                    }
                }
            }
            if nonneg < margs.len() {
                return yes(true);
            }
            unknown()
        }
        "Pow" => {
            if is_number(e) {
                return Ok(Value(number_sign(c, e, true)?));
            }
            let (b, x) = (&args[0], &args[1]);
            if a.askp(Pred::Positive, b)? == Some(true) && a.askp(Pred::Real, x)? == Some(true) {
                return yes(true);
            }
            if a.askp(Pred::Negative, b)? == Some(true) {
                if a.askp(Pred::Even, x)? == Some(true) {
                    return yes(true);
                }
                if a.askp(Pred::Odd, x)? == Some(true) {
                    return yes(false);
                }
            }
            unknown()
        }
        "exp" => positive_exp(a, &args[0]),
        "log" => {
            let x = &args[0];
            let r = a.askp(Pred::Real, x)?;
            if r != Some(true) {
                return Ok(Value(r));
            }
            let xm1 = c.sub_(x, &c.int(1));
            if a.askp(Pred::Positive, &xm1)? == Some(true) {
                return yes(true);
            }
            if a.askp(Pred::Negative, &xm1)? == Some(true) {
                return yes(false);
            }
            unknown()
        }
        "factorial" => {
            let x = &args[0];
            if a.ask_and(vec![a.q(Pred::Integer, x), a.q(Pred::Positive, x)])? == Some(true) {
                return yes(true);
            }
            unknown()
        }
        "ImaginaryUnit" => yes(false),
        "Abs" => Ok(Value(a.askp(Pred::NonZero, e)?)),
        // atan(oo) = pi/2 is positive.
        "atan" => Ok(Value(a.askp(Pred::ExtendedPositive, &args[0])?)),
        "asin" => {
            let x = &args[0];
            let xm1 = c.sub_(x, &c.int(1));
            let xp1 = c.add_(vec![x.clone(), c.int(1)]);
            if a.ask_and(vec![a.q(Pred::Positive, x), a.q(Pred::NonPositive, &xm1)])? == Some(true)
            {
                return yes(true);
            }
            if a.ask_and(vec![a.q(Pred::Negative, x), a.q(Pred::NonNegative, &xp1)])? == Some(true)
            {
                return yes(false);
            }
            unknown()
        }
        "acos" => {
            let x = &args[0];
            let xm1 = c.sub_(x, &c.int(1));
            let xp1 = c.add_(vec![x.clone(), c.int(1)]);
            // acos(1) = 0 is not positive: x < 1 strictly.
            if a.ask_and(vec![
                a.q(Pred::Negative, &xm1),
                a.q(Pred::NonNegative, &xp1),
            ])? == Some(true)
            {
                return yes(true);
            }
            unknown()
        }
        // acot maps (-oo, 0) to (-pi/2, 0) and [0, oo) to (0, pi/2]
        // (acot(-1) = -pi/4, acot(0) = pi/2); a non-real argument gives a
        // non-real value and acot(+-oo) = 0.
        "acot" => Ok(Value(a.askp(Pred::NonNegative, &args[0])?)),
        "NaN" => unknown(),
        "Expr" => old_fact(e, Fact::Positive),
        "Basic" => {
            if is_number(e) {
                return Ok(Value(number_sign(c, e, true)?));
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// The handlers of the extended predicates, registered on `object`:
/// the disjunction of their primitive predicates.
pub fn extended(a: &Asker, p: Pred, cls: &str, e: &Expr) -> Result<Step> {
    use Pred::*;
    if cls != "object" {
        return Ok(Next);
    }
    let parts: &[Pred] = match p {
        ExtendedNegative => &[Negative, NegativeInfinite],
        ExtendedPositive => &[Positive, PositiveInfinite],
        ExtendedNonZero => &[NegativeInfinite, Negative, Positive, PositiveInfinite],
        ExtendedNonPositive => &[NegativeInfinite, Negative, Zero],
        ExtendedNonNegative => &[Zero, Positive, PositiveInfinite],
        _ => return Ok(Next),
    };
    Ok(Value(a.ask_or(parts.iter().map(|&q| a.q(q, e)).collect())?))
}
