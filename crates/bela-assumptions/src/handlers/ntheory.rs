//! `handlers/ntheory.py`: the handlers of `Q.prime`, `Q.composite`,
//! `Q.even` and `Q.odd`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::numeric::{equals_int, has_float, round_int};
use super::{Next, Step, Value, unknown, yes};
use crate::Result;
use crate::ask::Asker;
use crate::assume::{Fact, is_number};
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use crate::predicate::Pred;

/// The old-style fact as a handler: `MDNotImplementedError` when unknown.
pub fn old_fact(e: &Expr, f: Fact) -> Result<Step> {
    match crate::assume::ask(e, f) {
        Some(v) => yes(v),
        None => Ok(Next),
    }
}

/// `_PrimePredicate_number`.
fn prime_number(a: &Asker, e: &Expr) -> Result<Step> {
    let exact = !has_float(e);
    let Some(i) = round_int(a.ctx, e) else {
        return yes(false);
    };
    if equals_int(a.ctx, e, &i)? == Some(false) {
        return yes(false);
    }
    if exact {
        return yes(bela_ntheory::isprime(&i.to_big()));
    }
    // when not exact, we won't give a True or False since the number
    // represents an approximate value
    unknown()
}

/// `PrimePredicate`'s handlers.
pub fn prime(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "Integer" => match e.as_number() {
            Some(Number::Integer(i)) => yes(bela_ntheory::isprime(&i.to_big())),
            _ => unknown(),
        },
        "Rational" | "Infinity" | "NegativeInfinity" | "ImaginaryUnit" => yes(false),
        "Float" | "NumberSymbol" => prime_number(a, e),
        "NaN" => unknown(),
        "Mul" => {
            if is_number(e) {
                return prime_number(a, e);
            }
            let args = crate::order::sympy_args(e);
            for arg in &args {
                if a.askp(Pred::Integer, arg)? != Some(true) {
                    return unknown();
                }
            }
            for arg in &args {
                if is_number(arg) && crate::assume::ask(arg, Fact::Composite) == Some(true) {
                    return yes(false);
                }
            }
            unknown()
        }
        // Integer**Integer -> !Prime, unless the exponent is 1 and the base
        // prime
        "Pow" => {
            // Structural rules before the numeric path, which would
            // evaluate a huge exact power.
            let (b, x) = (&args[0], &args[1]);
            if a.askp(Pred::Integer, x)? == Some(true) && a.askp(Pred::Integer, b)? == Some(true) {
                let prime_base = a.askp(Pred::Prime, b)?;
                if prime_base == Some(false) {
                    return yes(false);
                }
                let is_exp_one = a.ask(&a.ctx.q(Pred::Eq, &[x.clone(), a.ctx.int(1)]))?;
                if is_exp_one == Some(false) {
                    return yes(false);
                }
                if prime_base == Some(true) && is_exp_one == Some(true) {
                    return yes(true);
                }
            }
            if is_number(e) {
                return prime_number(a, e);
            }
            unknown()
        }
        "Expr" => old_fact(e, Fact::Prime),
        "Basic" => {
            if is_number(e) {
                return prime_number(a, e);
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// `CompositePredicate`'s handlers.
pub fn composite(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        "Expr" => old_fact(e, Fact::Composite),
        "Basic" => {
            let positive = a.askp(Pred::Positive, e)?;
            if positive != Some(true) {
                return Ok(Value(positive));
            }
            let integer = a.askp(Pred::Integer, e)?;
            if integer != Some(true) {
                return Ok(Value(integer));
            }
            let Some(prime) = a.askp(Pred::Prime, e)? else {
                return unknown();
            };
            // Positive integer which is not prime is not necessarily
            // composite
            match a.ask(&a.ctx.q(Pred::Eq, &[e.clone(), a.ctx.int(1)]))? {
                Some(true) => yes(false),
                None => unknown(),
                Some(false) => yes(!prime),
            }
        }
        _ => Ok(Next),
    }
}

/// `_EvenPredicate_number`.
fn even_number(a: &Asker, e: &Expr) -> Result<Step> {
    if let Some(Number::Float(f)) = e.as_number() {
        if f.is_integer_valued() {
            return unknown();
        }
        return yes(false);
    }
    let Some(i) = round_int(a.ctx, e) else {
        return yes(false);
    };
    if equals_int(a.ctx, e, &i)? != Some(true) {
        return yes(false);
    }
    yes(i.is_even())
}

/// An exact integer tree can be evaluated in Z/2 without computing any
/// intermediate integer. Failing the bounded structural test delegates to
/// the ordinary handlers (e.g. for nonintegral powers, floats and symbols).
fn exact_odd(e: &Expr, work: &mut usize) -> Option<bool> {
    *work = work.checked_sub(1)?;
    match e.node() {
        Node::Number(Number::Integer(i)) => Some(!i.is_even()),
        Node::Add(args) => args
            .iter()
            .try_fold(false, |odd, arg| Some(odd ^ exact_odd(arg, work)?)),
        Node::Mul(args) => args
            .iter()
            .try_fold(true, |odd, arg| Some(odd & exact_odd(arg, work)?)),
        Node::Pow([base, exp]) if matches!(exp.as_number(), Some(n @ Number::Integer(_)) if n.is_positive()) => {
            exact_odd(base, work)
        }
        _ => None,
    }
}

/// `EvenPredicate`'s handlers.
pub fn even(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    if matches!(cls, "Add" | "Mul" | "Pow")
        && let Some(odd) = exact_odd(e, &mut 128)
    {
        return yes(!odd);
    }
    let args = e.args();
    match cls {
        "Integer" => match e.as_number() {
            Some(Number::Integer(i)) => yes(i.is_even()),
            _ => unknown(),
        },
        "Rational" | "Infinity" | "NegativeInfinity" | "ImaginaryUnit" => yes(false),
        "NumberSymbol" => even_number(a, e),
        "NaN" => unknown(),
        // Even * Integer -> Even; Even * Odd -> Even; Integer * Odd -> ?;
        // Odd * Odd -> Odd; Even * Even -> Even; Integer * Integer -> Even
        // if Integer + Integer = Odd; otherwise ?
        "Mul" => {
            if is_number(e) {
                return even_number(a, e);
            }
            let margs = crate::order::sympy_args(e);
            let (mut even, mut odd, mut irrational) = (false, 0, false);
            let mut acc = a.ctx.int(1);
            for arg in &margs {
                if a.askp(Pred::Integer, arg)? == Some(true) {
                    if a.askp(Pred::Even, arg)? == Some(true) {
                        even = true;
                    } else if a.askp(Pred::Odd, arg)? == Some(true) {
                        odd += 1;
                    } else if !even && !acc.is_one() {
                        let s = a.ctx.add_(vec![acc.clone(), arg.clone()]);
                        if a.askp(Pred::Odd, &s)? == Some(true) {
                            even = true;
                        }
                    }
                } else if a.askp(Pred::Irrational, arg)? == Some(true) {
                    // one irrational makes the result False, two make it
                    // undefined
                    if irrational {
                        return unknown();
                    }
                    irrational = true;
                } else {
                    return unknown();
                }
                acc = arg.clone();
            }
            if irrational {
                // An integer times an irrational is irrational, hence not
                // even, only when the integer is nonzero (0*sqrt(2) = 0).
                for arg in &margs {
                    if a.askp(Pred::Zero, arg)? != Some(false) {
                        return unknown();
                    }
                }
                return yes(false);
            }
            if even {
                return yes(true);
            }
            if odd == margs.len() {
                return yes(false);
            }
            unknown()
        }
        // Even + Odd -> Odd; Even + Even -> Even; Odd + Odd -> Even
        "Add" => {
            if is_number(e) {
                return even_number(a, e);
            }
            let mut result = true;
            for arg in crate::order::sympy_args(e) {
                if a.askp(Pred::Even, &arg)? == Some(true) {
                } else if a.askp(Pred::Odd, &arg)? == Some(true) {
                    result = !result;
                } else {
                    return unknown();
                }
            }
            yes(result)
        }
        "Pow" => {
            let (b, x) = (&args[0], &args[1]);
            let integer_exp = a.askp(Pred::Integer, x)? == Some(true);
            // An integer to a positive integer power has the base's parity.
            // Only for an integer base (sqrt(2)**2 = 2 is even), and before
            // the numeric path, which would evaluate a huge exact power.
            if integer_exp
                && a.askp(Pred::Positive, x)? == Some(true)
                && a.askp(Pred::Integer, b)? == Some(true)
            {
                return Ok(Value(a.askp(Pred::Even, b)?));
            }
            if is_number(e) {
                return even_number(a, e);
            }
            if integer_exp {
                let nn = a.ctx.not(&a.q(Pred::Negative, x))?;
                if a.ask_and(vec![nn, a.q(Pred::Odd, b)])? == Some(true) {
                    return yes(false);
                }
                if b.as_number().is_some_and(|n| *n == Number::int(-1)) {
                    return yes(false);
                }
            }
            unknown()
        }
        "Abs" | "re" => {
            if a.askp(Pred::Real, &args[0])? == Some(true) {
                return Ok(Value(a.askp(Pred::Even, &args[0])?));
            }
            unknown()
        }
        "im" => {
            if a.askp(Pred::Real, &args[0])? == Some(true) {
                return yes(true);
            }
            unknown()
        }
        "Expr" => old_fact(e, Fact::Even),
        "Basic" => {
            if is_number(e) {
                return even_number(a, e);
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

/// `OddPredicate`'s handlers.
pub fn odd(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    if matches!(cls, "Add" | "Mul" | "Pow")
        && let Some(odd) = exact_odd(e, &mut 128)
    {
        return yes(odd);
    }
    match cls {
        "Expr" => old_fact(e, Fact::Odd),
        "Basic" => {
            let integer = a.askp(Pred::Integer, e)?;
            if integer == Some(true) {
                return Ok(Value(a.askp(Pred::Even, e)?.map(|v| !v)));
            }
            Ok(Value(integer))
        }
        _ => Ok(Next),
    }
}

/// Whether `e` is `S.NegativeOne`.
pub fn is_neg_one(e: &Expr) -> bool {
    e.as_number().is_some_and(|n| *n == Number::int(-1))
}

/// Whether `e` is `S.Exp1`.
pub fn is_e(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::E))
}
