//! `handlers/common.py`: the handlers of `Q.commutative` and `Q.is_true`,
//! and the helpers the other handlers share.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Next, Step, Value, unknown, yes};
use crate::Result;
use crate::ask::Asker;
use crate::assume::{Fact, fuzzy_and, fuzzy_group, fuzzy_or};
use crate::expr::{Compound, Expr, Node};
use crate::predicate::Pred;

/// `CommutativePredicate`'s handlers.
pub fn commutative(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    match cls {
        // Objects are expected to be commutative unless otherwise stated
        "Symbol" => {
            let assumps = a.ctx.conjuncts(&a.assumptions);
            let q = a.q(Pred::Commutative, e);
            let nq = a.ctx.not(&q)?;
            if let Some(c) = crate::assume::ask(e, Fact::Commutative) {
                return yes(c && !assumps.contains(&nq));
            }
            if assumps.contains(&q) {
                return yes(true);
            } else if assumps.contains(&nq) {
                return yes(false);
            }
            yes(true)
        }
        "Number" | "NaN" => yes(true),
        "Basic" => {
            for arg in crate::order::sympy_args(e) {
                if a.askp(Pred::Commutative, &arg)? != Some(true) {
                    return yes(false);
                }
            }
            yes(true)
        }
        _ => Ok(Next),
    }
}

/// `IsTruePredicate`'s handlers.
pub fn is_true(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "BooleanTrue" => yes(true),
        "BooleanFalse" => yes(false),
        "AppliedPredicate" => Ok(Value(a.ask(e)?)),
        "Not" => {
            let arg = &args[0];
            if matches!(arg.node(), Node::Symbol(_)) {
                // symbol used as abstract boolean object
                return unknown();
            }
            Ok(Value(a.ask(arg)?.map(|v| !v)))
        }
        "Or" => {
            let mut result = Some(false);
            for arg in args {
                match a.ask(arg)? {
                    Some(true) => return yes(true),
                    None => result = None,
                    Some(false) => {}
                }
            }
            Ok(Value(result))
        }
        "And" => {
            let mut result = Some(true);
            for arg in args {
                match a.ask(arg)? {
                    Some(false) => return yes(false),
                    None => result = None,
                    Some(true) => {}
                }
            }
            Ok(Value(result))
        }
        "Implies" => {
            let np = a.ctx.not(&args[0])?;
            Ok(Value(a.ask_or(vec![np, args[1].clone()])?))
        }
        "Equivalent" if args.len() == 2 => {
            let Some(pt) = a.ask(&args[0])? else {
                return unknown();
            };
            let Some(qt) = a.ask(&args[1])? else {
                return unknown();
            };
            yes(pt == qt)
        }
        _ => Ok(Next),
    }
}

/// `test_closed_group(expr, assumptions, key)`: the predicate holds for
/// all the arguments (`_fuzzy_group` with `quick_exit`).
pub fn closed_group(a: &Asker, e: &Expr, key: Pred) -> Result<Option<bool>> {
    // `_fuzzy_group` stops at the first None and at a second False.
    let mut vals = vec![];
    let mut falses = 0;
    for arg in crate::order::sympy_args(e) {
        let v = a.askp(key, &arg)?;
        vals.push(v);
        falses += usize::from(v == Some(false));
        if v.is_none() || falses > 1 {
            break;
        }
    }
    Ok(fuzzy_group(vals, true))
}

/// `closed_group` for a product under a predicate closed under
/// multiplication whose complement a zero factor absorbs (rational,
/// algebraic): all factors `key` -> `key`; exactly one factor not `key`
/// and every other factor known nonzero -> not `key` (`0*pi` is rational).
pub fn closed_product(a: &Asker, e: &Expr, key: Pred) -> Result<Option<bool>> {
    let args = crate::order::sympy_args(e);
    let mut odd_one = None;
    for (i, arg) in args.iter().enumerate() {
        match a.askp(key, arg)? {
            Some(true) => {}
            Some(false) if odd_one.is_none() => odd_one = Some(i),
            _ => return Ok(None),
        }
    }
    let Some(i) = odd_one else {
        return Ok(Some(true));
    };
    for (j, arg) in args.iter().enumerate() {
        if j != i && a.askp(Pred::Zero, arg)? != Some(false) {
            return Ok(None);
        }
    }
    Ok(Some(false))
}

/// `Q.extended_real` of a sum: like `closed_group`, except that extended
/// reals sum to an extended real only when `oo` and `-oo` cannot meet.
pub fn extended_real_sum(a: &Asker, e: &Expr) -> Result<Option<bool>> {
    let r = closed_group(a, e, Pred::ExtendedReal)?;
    if r != Some(true) {
        return Ok(r);
    }
    let args = crate::order::sympy_args(e);
    let mut maybe_infinite = 0;
    for arg in &args {
        if a.askp(Pred::Finite, arg)? != Some(true) {
            maybe_infinite += 1;
        }
    }
    if maybe_infinite <= 1 {
        return Ok(Some(true));
    }
    for sign in [Pred::ExtendedNonNegative, Pred::ExtendedNonPositive] {
        let mut all = true;
        for arg in &args {
            if a.askp(sign, arg)? != Some(true) {
                all = false;
                break;
            }
        }
        if all {
            return Ok(Some(true));
        }
    }
    Ok(None)
}

/// `Q.extended_real` of a product: all factors extended real gives an
/// extended real unless `0*oo` (nan) can occur; one factor not extended
/// real makes the product not extended real when the others are nonzero.
pub fn extended_real_product(a: &Asker, e: &Expr) -> Result<Option<bool>> {
    let args = crate::order::sympy_args(e);
    let mut odd_one = None;
    for (i, arg) in args.iter().enumerate() {
        match a.askp(Pred::ExtendedReal, arg)? {
            Some(true) => {}
            Some(false) if odd_one.is_none() => odd_one = Some(i),
            _ => return Ok(None),
        }
    }
    let mut all_nonzero = true;
    for (j, arg) in args.iter().enumerate() {
        if Some(j) != odd_one && a.askp(Pred::Zero, arg)? != Some(false) {
            all_nonzero = false;
            break;
        }
    }
    if odd_one.is_some() {
        return Ok(if all_nonzero { Some(false) } else { None });
    }
    if all_nonzero {
        return Ok(Some(true));
    }
    // nan needs a factor that may be zero and a different one that may be
    // infinite (`-x` is extended real for extended real `x`).
    let (mut maybe_zero, mut maybe_infinite) = (vec![], vec![]);
    for (i, arg) in args.iter().enumerate() {
        if a.askp(Pred::Zero, arg)? != Some(false) {
            maybe_zero.push(i);
        }
        if a.askp(Pred::Finite, arg)? != Some(true) {
            maybe_infinite.push(i);
        }
    }
    if maybe_infinite.is_empty() || (maybe_zero.len() == 1 && maybe_zero == maybe_infinite) {
        return Ok(Some(true));
    }
    Ok(None)
}

/// `ask_all(*queries)`.
pub fn ask_all(a: &Asker, queries: Vec<Expr>) -> Result<Option<bool>> {
    let mut vals = vec![];
    for q in queries {
        let v = a.ask(&q)?;
        vals.push(v);
        if v == Some(false) {
            break;
        }
    }
    Ok(fuzzy_and(vals))
}

/// `ask_any(*queries)`.
pub fn ask_any(a: &Asker, queries: Vec<Expr>) -> Result<Option<bool>> {
    let mut vals = vec![];
    for q in queries {
        let v = a.ask(&q)?;
        vals.push(v);
        if v == Some(true) {
            break;
        }
    }
    Ok(fuzzy_or(vals))
}

/// Whether `e` is the node of `Func` `f` (or a compound kind).
pub fn is_func(e: &Expr, f: crate::expr::Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

/// Whether `e` is a `Compound` of kind `k`.
pub fn is_compound(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(j, _) if *j == k)
}
