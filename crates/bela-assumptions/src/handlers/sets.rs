//! `handlers/sets.py`: the handlers of `Q.integer`, `Q.rational`,
//! `Q.irrational`, `Q.real`, `Q.extended_real`, `Q.hermitian`,
//! `Q.complex`, `Q.imaginary`, `Q.antihermitian` and `Q.algebraic`.
//!
//! SymPy also has handlers for `AlgebraicNumber`, matrices, `Trace`,
//! `Determinant` and `MatrixElement`, which bela doesn't have as
//! expressions.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::common::{
    ask_all, ask_any, closed_group, closed_product, extended_real_product, extended_real_sum,
};
use super::ntheory::old_fact;
use super::numeric::{equals_int, evalf2, is_zero_number, round_int, significant};
use super::order::over_i_pi;
use super::{Next, Step, Value, unknown, yes};
use crate::Result;
use crate::ask::Asker;
use crate::assume::{Fact, is_number};
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;
use crate::predicate::Pred;
use bela_core::ext::certified_sign::{certified_ordering, untrusted_evaluation};

/// `_IntegerPredicate_number`.
fn integer_number(a: &Asker, e: &Expr) -> Result<Step> {
    let Some(i) = round_int(a.ctx, e) else {
        return yes(false);
    };
    yes(equals_int(a.ctx, e, &i)? == Some(true))
}

/// `expr.q` of a Rational.
fn denominator(e: &Expr) -> Option<crate::number::Integer> {
    match e.as_number()? {
        Number::Integer(_) => Some(1.into()),
        Number::Rational(r) => Some(r.denom().clone()),
        _ => None,
    }
}

/// `IntegerPredicate`'s handlers.
pub fn integer(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let c = a.ctx;
    match cls {
        "Integer" => yes(true),
        "Exp1" | "GoldenRatio" | "ImaginaryUnit" | "Infinity" | "NegativeInfinity" | "Pi"
        | "Rational" | "TribonacciConstant" => yes(false),
        // Integer + Integer -> Integer; Integer + !Integer -> !Integer;
        // !Integer + !Integer -> ?
        "Add" => {
            if is_number(e) {
                return integer_number(a, e);
            }
            Ok(Value(closed_group(a, e, Pred::Integer)?))
        }
        "Pow" => {
            // The structural rules come first: the numeric path would
            // evaluate a huge exact power (3**(10**8)).
            let (b, x) = (&args[0], &args[1]);
            let nz = c.not(&a.q(Pred::Zero, b))?;
            if ask_all(a, vec![nz, a.q(Pred::Finite, b), a.q(Pred::Zero, x)])? == Some(true) {
                return yes(true);
            }
            if ask_all(a, vec![a.q(Pred::Integer, b), a.q(Pred::Integer, x)])? == Some(true) {
                let nnz = c.and_or(
                    true,
                    vec![a.q(Pred::NonNegative, x), c.not(&a.q(Pred::Zero, b))?],
                )?;
                let bm1 = c.sub_(b, &c.int(1));
                let bp1 = c.add_(vec![b.clone(), c.int(1)]);
                if ask_any(
                    a,
                    vec![
                        a.q(Pred::Positive, x),
                        nnz,
                        a.q(Pred::Zero, &bm1),
                        a.q(Pred::Zero, &bp1),
                    ],
                )? == Some(true)
                {
                    return yes(true);
                }
            }
            if is_number(e) {
                return integer_number(a, e);
            }
            unknown()
        }
        // Integer*Integer -> Integer; Integer*Irrational -> !Integer;
        // Odd/Even -> !Integer; Integer*Rational -> ?
        "Mul" => {
            if is_number(e) {
                return integer_number(a, e);
            }
            let mut output = true;
            for arg in crate::order::sympy_args(e) {
                if a.askp(Pred::Integer, &arg)? != Some(true) {
                    if matches!(
                        arg.as_number(),
                        Some(Number::Integer(_) | Number::Rational(_))
                    ) {
                        let q = denominator(&arg).expect("rational");
                        if q == 2.into() {
                            let two_e = c.mul_(vec![c.int(2), e.clone()]);
                            return Ok(Value(a.askp(Pred::Even, &two_e)?));
                        }
                        // `~(arg.q & 1)` is a nonzero int, always true.
                        return unknown();
                    } else if a.askp(Pred::Irrational, &arg)? == Some(true) {
                        if output {
                            output = false;
                        } else {
                            return unknown();
                        }
                    } else {
                        return unknown();
                    }
                }
            }
            if !output {
                // An integer times an irrational is not an integer only
                // when the integer is nonzero (0*sqrt(2) = 0).
                for arg in crate::order::sympy_args(e) {
                    if a.askp(Pred::Zero, &arg)? != Some(false) {
                        return unknown();
                    }
                }
            }
            yes(output)
        }
        "Abs" => {
            if a.askp(Pred::Integer, &args[0])? == Some(true) {
                return yes(true);
            }
            unknown()
        }
        "Expr" => old_fact(e, Fact::Integer),
        _ => Ok(Next),
    }
}

/// `RationalPredicate`'s handlers.
pub fn rational(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let c = a.ctx;
    match cls {
        "Rational" => yes(true),
        "Float" => unknown(),
        "Exp1" | "GoldenRatio" | "ImaginaryUnit" | "Infinity" | "NegativeInfinity" | "Pi"
        | "TribonacciConstant" => yes(false),
        // Rational + Rational -> Rational; Rational + !Rational ->
        // !Rational; !Rational + !Rational -> ?
        "Add" | "Mul" => {
            if is_number(e) {
                let (_, im) = c.as_real_imag_pub(e)?;
                if !is_zero_number(&im) {
                    return yes(false);
                }
            }
            if matches!(e.node(), Node::Mul(_)) {
                return Ok(Value(closed_product(a, e, Pred::Rational)?));
            }
            Ok(Value(closed_group(a, e, Pred::Rational)?))
        }
        // Rational ** Integer -> Rational; Irrational ** Rational ->
        // Irrational; Rational ** Irrational -> ?
        "Pow" => {
            let (b, x) = (&args[0], &args[1]);
            let is_exp_integer = a.askp(Pred::Integer, x)?;
            if is_exp_integer == Some(true) {
                if a.askp(Pred::Rational, b)? == Some(true) {
                    let is_base_zero = a.askp(Pred::Zero, b)?;
                    if is_base_zero == Some(false) {
                        return yes(true);
                    }
                    if is_base_zero == Some(true)
                        && a.ask_plain(&a.q(Pred::Positive, x))? == Some(true)
                    {
                        return yes(true);
                    }
                }
                if a.askp(Pred::Algebraic, b)? == Some(false) {
                    return Ok(Value(a.askp(Pred::Zero, x)?));
                }
                if a.askp(Pred::Irrational, b)? == Some(true)
                    && a.ask_plain(&c.q(Pred::Eq, &[x.clone(), c.int(-1)]))? == Some(true)
                {
                    return yes(false);
                }
                return unknown();
            } else if a.askp(Pred::Rational, x)? == Some(true) {
                if a.askp(Pred::Prime, b)? == Some(true) && is_exp_integer == Some(false) {
                    return yes(false);
                }
                if a.ask_plain(&a.q(Pred::Zero, b))? == Some(true)
                    && a.ask_plain(&a.q(Pred::Positive, x))? == Some(true)
                {
                    return yes(true);
                }
                if a.ask_plain(&c.q(Pred::Eq, &[b.clone(), c.int(1)]))? == Some(true) {
                    return yes(true);
                }
            }
            unknown()
        }
        "asin" | "atan" | "cos" | "sin" | "tan" | "exp" => {
            let x = &args[0];
            if a.askp(Pred::Rational, x)? == Some(true) {
                return Ok(Value(a.ask_not(Pred::NonZero, x)?));
            }
            unknown()
        }
        "acot" | "cot" => {
            if a.askp(Pred::Rational, &args[0])? == Some(true) {
                return yes(false);
            }
            unknown()
        }
        "acos" | "log" => {
            let x = &args[0];
            if a.askp(Pred::Rational, x)? == Some(true) {
                return Ok(Value(a.ask_not(Pred::NonZero, &c.sub_(x, &c.int(1)))?));
            }
            unknown()
        }
        "Expr" => old_fact(e, Fact::Rational),
        _ => Ok(Next),
    }
}

/// `IrrationalPredicate`'s handlers.
pub fn irrational(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        "Expr" => old_fact(e, Fact::Irrational),
        "Basic" => {
            let real = a.askp(Pred::Real, e)?;
            if real == Some(true) {
                return Ok(Value(a.askp(Pred::Rational, e)?.map(|v| !v)));
            }
            Ok(Value(real))
        }
        _ => Ok(Next),
    }
}

/// `_RealPredicate_number`.
fn real_number(a: &Asker, e: &Expr) -> Result<Step> {
    let (re, im) = a.ctx.as_real_imag_pub(e)?;
    match evalf2(a.ctx, &im) {
        Some(i) if significant(&i) && untrusted_evaluation(&im, &i) => {
            // A rounded zero proves nothing; a certified sign does.
            match certified_ordering(&im) {
                Some(_) => yes(false),
                None => unknown(),
            }
        }
        // Q.real implies finite: oo + 1 has no imaginary part but is not
        // real.
        Some(i) if significant(&i) && is_zero_number(&i) && !finite_value(a, &re) => unknown(),
        Some(i) if significant(&i) => yes(is_zero_number(&i)),
        _ => unknown(),
    }
}

/// `_Imaginary_number`.
fn imaginary_number(a: &Asker, e: &Expr) -> Result<Step> {
    let (re, im) = a.ctx.as_real_imag_pub(e)?;
    match evalf2(a.ctx, &re) {
        Some(r) if significant(&r) && untrusted_evaluation(&re, &r) => {
            // A rounded zero proves nothing; a certified sign does.
            match certified_ordering(&re) {
                Some(_) => yes(false),
                None => unknown(),
            }
        }
        // Q.imaginary implies finite: I*oo is not imaginary.
        Some(r) if significant(&r) && is_zero_number(&r) && !finite_value(a, &im) => unknown(),
        Some(r) if significant(&r) => yes(is_zero_number(&r)),
        _ => unknown(),
    }
}

/// Whether `part` evaluates to a finite number (not `oo`, `zoo` or `nan`).
fn finite_value(a: &Asker, part: &Expr) -> bool {
    evalf2(a.ctx, part).is_some_and(|v| matches!(v.node(), Node::Number(_)))
}

/// Whether `e` is `exp(...)` (SymPy's `e.func == exp or (e.is_Pow and
/// e.base == E)`); its exponent.
fn exp_arg(e: &Expr) -> Option<&Expr> {
    match e.node() {
        Node::Func(Func::Exp, a) => Some(&a[0]),
        Node::Pow([b, x]) if matches!(b.node(), Node::Special(Special::E)) => Some(x),
        _ => None,
    }
}

/// `RealPredicate`'s handlers.
pub fn real(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let c = a.ctx;
    match cls {
        "Abs" => Ok(Value(a.askp(Pred::Finite, &args[0])?)),
        "Exp1" | "Float" | "GoldenRatio" | "Pi" | "Rational" | "TribonacciConstant" => yes(true),
        "re" | "im" => super::calculus::finite(a, cls, e),
        "ImaginaryUnit" | "Infinity" | "NegativeInfinity" => yes(false),
        // Real + Real -> Real; Real + (Complex & !Real) -> !Real
        "Add" => {
            if is_number(e) {
                return real_number(a, e);
            }
            Ok(Value(closed_group(a, e, Pred::Real)?))
        }
        // Real*Real -> Real; Real*Imaginary -> !Real;
        // Imaginary*Imaginary -> Real
        "Mul" => {
            if is_number(e) {
                return real_number(a, e);
            }
            let mut result = true;
            for arg in crate::order::sympy_args(e) {
                if a.askp(Pred::Real, &arg)? == Some(true) {
                } else if a.askp(Pred::Imaginary, &arg)? == Some(true) {
                    result = !result;
                } else {
                    return unknown();
                }
            }
            if result {
                yes(true)
            } else {
                // An odd imaginary parity is nonreal only if the product
                // is nonzero. A zero product is real; unknown stays unknown.
                Ok(Value(a.askp(Pred::Zero, e)?))
            }
        }
        "Pow" => {
            if is_number(e) {
                return real_number(a, e);
            }
            let (b, x) = (&args[0], &args[1]);
            if a.askp(Pred::Zero, x)? == Some(true) {
                return yes(true);
            }
            if let Some(bx) = exp_arg(b) {
                if a.askp(Pred::Imaginary, bx)? == Some(true)
                    && a.askp(Pred::Imaginary, x)? == Some(true)
                {
                    return yes(true);
                }
                // If i = (exp's arg)/(I*pi) is an integer or half-integer
                // multiple of I*pi then 2*i is an integer, and
                // exp(i*I*pi) = (-1)**i.
                let i = over_i_pi(a, bx);
                let two_i = c.mul_(vec![c.int(2), i.clone()]);
                if a.askp(Pred::Integer, &two_i)? == Some(true) {
                    let m = c.pow_(&c.pow_(&c.int(-1), &i), x);
                    return Ok(Value(a.askp(Pred::Real, &m)?));
                }
                return unknown();
            }
            if a.askp(Pred::Imaginary, b)? == Some(true) && a.askp(Pred::Integer, x)? == Some(true)
            {
                return Ok(Value(a.askp(Pred::Odd, x)?.map(|v| !v)));
            }
            if a.askp(Pred::Imaginary, x)? == Some(true) {
                let lg = c.func_(Func::Log, vec![b.clone()]);
                if a.askp(Pred::Imaginary, &lg)? == Some(true) {
                    // Log(b) purely imaginary implies exp(x*Log(b)) real.
                    return yes(true);
                }
                // The converse is false: the phase can be an integer
                // multiple of pi, and an exponent may specialize to zero.
                // E.g. 5**(I*n) with n=0 is 1, NOT nonreal.
                return unknown();
            }
            if a.askp(Pred::Real, b)? == Some(true) && a.askp(Pred::Real, x)? == Some(true) {
                // Only a base known to be zero settles it here; a base that
                // may be zero falls through to the sign-of-base rules
                // (sqrt(x) for real x of unknown sign is not real).
                let zero = a.askp(Pred::Zero, b)?;
                if zero == Some(true) {
                    if a.askp(Pred::Positive, x)? == Some(true) {
                        return yes(true);
                    }
                    return unknown();
                }
                let even_q = match x.as_number() {
                    Some(Number::Integer(_) | Number::Rational(_)) => {
                        let q = c.integer(denominator(x).expect("rational"));
                        a.askp(Pred::Even, &q)? == Some(true)
                    }
                    _ => false,
                };
                if even_q {
                    // b**(p/q), q even: real iff b > 0, or b == 0 with
                    // p/q > 0 (0**(-1/2) is zoo).
                    if zero != Some(false) && a.askp(Pred::Positive, x)? == Some(true) {
                        return Ok(Value(a.askp(Pred::NonNegative, b)?));
                    }
                    return Ok(Value(a.askp(Pred::Positive, b)?));
                } else if a.askp(Pred::Positive, b)? == Some(true) {
                    return yes(true);
                } else if a.askp(Pred::Integer, x)? == Some(true)
                    && (zero == Some(false) || a.askp(Pred::NonNegative, x)? == Some(true))
                {
                    // 0**negative is zoo.
                    return yes(true);
                }
            }
            unknown()
        }
        "cos" | "sin" => {
            if a.askp(Pred::Real, &args[0])? == Some(true) {
                return yes(true);
            }
            unknown()
        }
        "exp" => {
            let x = &args[0];
            Ok(Value(a.ask_or(vec![
                a.q(Pred::Integer, &over_i_pi(a, x)),
                a.q(Pred::Real, x),
            ])?))
        }
        "log" => Ok(Value(a.askp(Pred::Positive, &args[0])?)),
        "Expr" => old_fact(e, Fact::Real),
        _ => Ok(Next),
    }
}

/// `ExtendedRealPredicate`'s handlers.
pub fn extended_real(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    use Pred::*;
    match cls {
        "Infinity" | "NegativeInfinity" => yes(true),
        "Add" => Ok(Value(extended_real_sum(a, e)?)),
        "Mul" => Ok(Value(extended_real_product(a, e)?)),
        // real**real need not be real ((-1)**(1/2)); only a finite real
        // power is known extended real here.
        "Pow" => Ok(Value(a.askp(Real, e)?.filter(|&v| v))),
        "object" => Ok(Value(
            a.ask_or(
                [NegativeInfinite, Negative, Zero, Positive, PositiveInfinite]
                    .iter()
                    .map(|&p| a.q(p, e))
                    .collect(),
            )?,
        )),
        _ => Ok(Next),
    }
}

/// The shared `Mul` handler of `Q.hermitian` (`start` true) and
/// `Q.antihermitian` (`start` false), for at most one noncommutative
/// factor.
fn hermitian_mul(a: &Asker, e: &Expr, start: bool) -> Result<Step> {
    if is_number(e) {
        return Ok(Next);
    }
    let mut nccount = 0;
    let mut result = start;
    for arg in crate::order::sympy_args(e) {
        if a.askp(Pred::Antihermitian, &arg)? == Some(true) {
            result = !result;
        } else if a.askp(Pred::Hermitian, &arg)? != Some(true) {
            return unknown();
        }
        if a.ask_not(Pred::Commutative, &arg)? == Some(true) {
            nccount += 1;
            if nccount > 1 {
                return unknown();
            }
        }
    }
    if !result {
        // 0 is both hermitian and antihermitian: the parity rule excludes
        // the property only for a nonzero product (I*A with A = 0). The old
        // assumptions call a noncommutative symbol nonzero, because the
        // number 0 commutes; as an operator it may still be zero.
        if nccount > 0 {
            return unknown();
        }
        for arg in crate::order::sympy_args(e) {
            if a.askp(Pred::Zero, &arg)? != Some(false) {
                return unknown();
            }
        }
    }
    yes(result)
}

/// `HermitianPredicate`'s handlers.
pub fn hermitian(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        // Hermitian + Hermitian -> Hermitian; Hermitian + !Hermitian ->
        // !Hermitian
        "Add" => {
            if is_number(e) {
                return Ok(Next);
            }
            Ok(Value(closed_group(a, e, Pred::Hermitian)?))
        }
        "Mul" => hermitian_mul(a, e, true),
        // Hermitian**Integer -> Hermitian
        "Pow" => {
            if is_number(e) {
                return Ok(Next);
            }
            if a.askp(Pred::Hermitian, &args[0])? == Some(true)
                && a.askp(Pred::Integer, &args[1])? == Some(true)
            {
                return yes(true);
            }
            Ok(Next)
        }
        "cos" | "sin" | "exp" => {
            if a.askp(Pred::Hermitian, &args[0])? == Some(true) {
                return yes(true);
            }
            Ok(Next)
        }
        "object" => Ok(Value(a.askp(Pred::Real, e)?)),
        _ => Ok(Next),
    }
}

/// `ComplexPredicate`'s handlers.
pub fn complex(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "Abs" => Ok(Value(a.askp(Pred::Finite, &args[0])?)),
        "exp" => super::calculus::exp_finite(a, &args[0], Pred::Complex),
        "cos" | "im" | "log" | "re" | "sin" => super::calculus::finite(a, cls, e),
        "ImaginaryUnit" | "NumberSymbol" => yes(true),
        "Infinity" | "NegativeInfinity" => yes(false),
        "NaN" => unknown(),
        "Number" => yes(true),
        // A complex factor that is zero times a non-complex (infinite or
        // nan) one is nan, so `closed_group` holds for sums and products.
        "Add" | "Mul" => Ok(Value(closed_group(a, e, Pred::Complex)?)),
        // 0**negative is zoo and oo**0 is 1: complex**complex is complex
        // only for a nonzero base or a nonnegative exponent.
        "Pow" => {
            if closed_group(a, e, Pred::Complex)? == Some(true)
                && (a.askp(Pred::Zero, &args[0])? == Some(false)
                    || a.askp(Pred::NonNegative, &args[1])? == Some(true))
            {
                return yes(true);
            }
            unknown()
        }
        "Expr" => old_fact(e, Fact::Complex),
        _ => Ok(Next),
    }
}

/// `Q.imaginary(exp(x))`, in either of its forms (`exp(x)`, `E**x`). exp of
/// a real is positive. Of the x/(I*pi) test only integers and half-integers
/// settle anything: it ignores Re(x), and exp(1 + I*pi/2) = E*I is
/// imaginary.
pub(super) fn imaginary_exp(a: &Asker, x: &Expr) -> Result<Step> {
    if a.askp(Pred::Real, x)? == Some(true) {
        return yes(false);
    }
    let c = a.ctx;
    let ai = over_i_pi(a, x);
    match a.askp(Pred::Integer, &ai)? {
        // exp(k*I*pi) is 1 or -1.
        Some(true) => yes(false),
        Some(false) if a.askp(Pred::Integer, &c.mul_(vec![c.int(2), ai]))? == Some(true) => {
            yes(true)
        }
        _ => unknown(),
    }
}

/// `ImaginaryPredicate`'s handlers.
pub fn imaginary(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let c = a.ctx;
    match cls {
        "ImaginaryUnit" => yes(true),
        // Imaginary + Imaginary -> Imaginary; Imaginary + Complex -> ?;
        // Imaginary + Real -> !Imaginary
        "Add" => {
            if is_number(e) {
                return imaginary_number(a, e);
            }
            let margs = crate::order::sympy_args(e);
            let mut reals = 0;
            for arg in &margs {
                if a.askp(Pred::Imaginary, arg)? == Some(true) {
                } else if a.askp(Pred::Real, arg)? == Some(true) {
                    reals += 1;
                } else {
                    return unknown();
                }
            }
            if reals == margs.len() {
                return yes(false);
            }
            if reals == 0 {
                // Imaginaries can cancel (I + -I = 0, not imaginary).
                return unknown();
            }
            if reals == 1 {
                // A nonzero real term leaves a nonzero real part; a zero
                // one leaves the imaginary terms. (Two reals could sum to
                // 0, giving an imaginary.)
                for arg in &margs {
                    if a.askp(Pred::Real, arg)? == Some(true) {
                        if a.askp(Pred::Zero, arg)? == Some(false) {
                            return yes(false);
                        }
                        return unknown();
                    }
                }
            }
            unknown()
        }
        // Real*Imaginary -> Imaginary; Imaginary*Imaginary -> Real
        "Mul" => {
            if is_number(e) {
                return imaginary_number(a, e);
            }
            let mut result = false;
            let mut real_zero = Some(false);
            let margs = crate::order::sympy_args(e);
            for arg in &margs {
                if a.askp(Pred::Imaginary, arg)? == Some(true) {
                    result = !result;
                } else if a.askp(Pred::Real, arg)? != Some(true) {
                    return unknown();
                } else if real_zero != Some(true) {
                    // 0 is not imaginary: a real factor must be nonzero.
                    match a.askp(Pred::Zero, arg)? {
                        Some(false) => {}
                        z => real_zero = z,
                    }
                }
            }
            // (SymPy's `reals` counter is never incremented.)
            if margs.is_empty() {
                return yes(false);
            }
            if result {
                return Ok(Value(real_zero.map(|z| !z)));
            }
            yes(false)
        }
        "Pow" => {
            if is_number(e) {
                return imaginary_number(a, e);
            }
            let (b, x) = (&args[0], &args[1]);
            if let Some(bx) = exp_arg(b) {
                if a.askp(Pred::Imaginary, bx)? == Some(true) {
                    if a.askp(Pred::Imaginary, x)? == Some(true) {
                        return yes(false);
                    }
                    let i = over_i_pi(a, bx);
                    let two_i = c.mul_(vec![c.int(2), i.clone()]);
                    if a.askp(Pred::Integer, &two_i)? == Some(true) {
                        let m = c.pow_(&c.pow_(&c.int(-1), &i), x);
                        return Ok(Value(a.askp(Pred::Imaginary, &m)?));
                    }
                }
            }
            if a.askp(Pred::Imaginary, b)? == Some(true) && a.askp(Pred::Integer, x)? == Some(true)
            {
                return Ok(Value(a.askp(Pred::Odd, x)?));
            }
            if a.askp(Pred::Imaginary, x)? == Some(true) {
                let lg = c.func_(Func::Log, vec![b.clone()]);
                // I**i -> real, so not imaginary. A log that is not
                // imaginary settles nothing: E**(I*pi/2) = I.
                if a.askp(Pred::Imaginary, &lg)? == Some(true) {
                    return yes(false);
                }
            }
            if a.ask_and(vec![a.q(Pred::Real, b), a.q(Pred::Real, x)])? == Some(true) {
                if a.askp(Pred::Positive, b)? == Some(true) {
                    return yes(false);
                }
                let rat = a.askp(Pred::Rational, x)?;
                if rat != Some(true) {
                    return Ok(Value(rat));
                }
                if a.askp(Pred::Integer, x)? == Some(true) {
                    return yes(false);
                }
                let half = a.askp(Pred::Integer, &c.mul_(vec![c.int(2), x.clone()]))?;
                if half == Some(true) {
                    // `x` may still be an integer (`n/2`), which makes the
                    // power of a negative base real.
                    let negative = a.askp(Pred::Negative, b)?;
                    if negative == Some(true) && a.askp(Pred::Integer, x)? != Some(false) {
                        return unknown();
                    }
                    return Ok(Value(negative));
                }
                return Ok(Value(half));
            }
            unknown()
        }
        "log" => {
            let x = &args[0];
            if a.askp(Pred::Real, x)? == Some(true) {
                if a.askp(Pred::Positive, x)? == Some(true) {
                    return yes(false);
                }
                return unknown();
            }
            // XXX it should be enough to do
            // return ask(Q.nonpositive(expr.args[0]), assumptions)
            // but ask(Q.nonpositive(exp(x)), Q.imaginary(x)) -> None;
            // it should return True since exp(x) will be either 0 or complex
            if let Some(ex) = exp_arg(x) {
                let i = c.special(Special::ImaginaryUnit);
                if *ex == i || *ex == c.neg_(&i) {
                    return yes(true);
                }
            }
            // A non-imaginary argument settles nothing: log((1 + I)/sqrt(2))
            // is I*pi/4.
            unknown()
        }
        "exp" => imaginary_exp(a, &args[0]),
        "Number" | "NumberSymbol" => {
            let (_, im) = c.as_real_imag_pub(e)?;
            yes(!is_zero_number(&im))
        }
        "NaN" => unknown(),
        "Expr" => old_fact(e, Fact::Imaginary),
        _ => Ok(Next),
    }
}

/// `AntihermitianPredicate`'s handlers.
pub fn antihermitian(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        // Antihermitian + Antihermitian -> Antihermitian;
        // Antihermitian + !Antihermitian -> !Antihermitian
        "Add" => {
            if is_number(e) {
                return Ok(Next);
            }
            Ok(Value(closed_group(a, e, Pred::Antihermitian)?))
        }
        "Mul" => hermitian_mul(a, e, false),
        // Hermitian**Integer -> !Antihermitian; Antihermitian**Even ->
        // !Antihermitian; Antihermitian**Odd -> Antihermitian
        "Pow" => {
            if is_number(e) {
                return Ok(Next);
            }
            let (b, x) = (&args[0], &args[1]);
            if a.askp(Pred::Hermitian, b)? == Some(true) {
                if a.askp(Pred::Integer, x)? == Some(true) {
                    return yes(false);
                }
            } else if a.askp(Pred::Antihermitian, b)? == Some(true) {
                if a.askp(Pred::Even, x)? == Some(true) {
                    return yes(false);
                } else if a.askp(Pred::Odd, x)? == Some(true) {
                    return yes(true);
                }
            }
            Ok(Next)
        }
        "object" => {
            if a.askp(Pred::Zero, e)? == Some(true) {
                return yes(true);
            }
            Ok(Value(a.askp(Pred::Imaginary, e)?))
        }
        _ => Ok(Next),
    }
}

/// `AlgebraicPredicate`'s handlers.
pub fn algebraic(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let c = a.ctx;
    match cls {
        "Float" | "GoldenRatio" | "ImaginaryUnit" | "TribonacciConstant" => yes(true),
        "ComplexInfinity" | "Exp1" | "Infinity" | "NegativeInfinity" | "Pi" => yes(false),
        "Add" => Ok(Value(closed_group(a, e, Pred::Algebraic)?)),
        "Mul" => Ok(Value(closed_product(a, e, Pred::Algebraic)?)),
        "Pow" => {
            let (b, x) = (&args[0], &args[1]);
            if matches!(b.node(), Node::Special(Special::Pi)) {
                if a.askp(Pred::Integer, x)? == Some(true)
                    && a.askp(Pred::Positive, x)? == Some(true)
                {
                    return yes(false);
                }
                return unknown();
            }
            let exp_rational = a.askp(Pred::Rational, x)?;
            let base_algebraic = a.askp(Pred::Algebraic, b)?;
            let exp_algebraic = a.askp(Pred::Algebraic, x)?;
            if base_algebraic == Some(true) && exp_algebraic == Some(true) {
                if exp_rational == Some(true) {
                    let base_zero = a.askp(Pred::Zero, b)?;
                    if base_zero == Some(false) || a.askp(Pred::NonNegative, x)? == Some(true) {
                        return yes(true);
                    }
                    if base_zero == Some(true) && a.askp(Pred::Negative, x)? == Some(true) {
                        return yes(false);
                    }
                    return unknown();
                }
                // Gelfond-Schneider: an algebraic base other than 0 and 1
                // to an irrational algebraic power is transcendental.
                let ne = c.and_or(
                    true,
                    vec![
                        c.q(Pred::Ne, &[b.clone(), c.int(0)]),
                        c.q(Pred::Ne, &[b.clone(), c.int(1)]),
                    ],
                )?;
                if a.ask_plain(&ne)? == Some(true) && exp_rational == Some(false) {
                    return yes(false);
                }
            }
            unknown()
        }
        "Rational" => yes(true),
        "asin" | "atan" | "cos" | "sin" | "tan" | "exp" => {
            let x = &args[0];
            // Lindemann: these are transcendental at every nonzero
            // algebraic point, real or not (Q.nonzero is real-only, so
            // `not nonzero` would call exp(I) algebraic).
            if a.askp(Pred::Algebraic, x)? == Some(true) {
                return Ok(Value(a.askp(Pred::Zero, x)?));
            }
            unknown()
        }
        "acot" | "cot" => {
            if a.askp(Pred::Algebraic, &args[0])? == Some(true) {
                return yes(false);
            }
            unknown()
        }
        "acos" | "log" => {
            let x = &args[0];
            if a.askp(Pred::Algebraic, x)? == Some(true) {
                return Ok(Value(a.askp(Pred::Zero, &c.sub_(x, &c.int(1)))?));
            }
            unknown()
        }
        _ => Ok(Next),
    }
}
