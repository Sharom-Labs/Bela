//! Limits that depend on the sign of a real parameter.
//!
//! Which of `x**a` and `x` leads at infinity depends on the sign of `a - 1`.
//! A step of the algorithms that needs an unknown sign fails with
//! [`undecided`] and never picks one. The limit is then taken for each sign on
//! its own ([`by_cases`]): the parameter gets a new variable for which the sign
//! is known, so that every step sees it.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::{Cell, RefCell};

use super::*;
use crate::assume::Fact;

/// How many signs a limit may be taken apart by, one inside of another.
const CASES: usize = 3;

/// The most pieces of an answer.
const PIECES: usize = 4;

thread_local! {
    static UNKNOWN: RefCell<Option<Expr>> = const { RefCell::new(None) };
    static OPEN: Cell<usize> = const { Cell::new(0) };
}

const MESSAGES: [&str; 2] = ["Not sure of sign of ", "Result depends on the sign of "];

/// Whether nothing else can find the sign of `e`: it has a parameter, or it is a
/// number on another sheet like `-1 - exp_polar(I*pi)`, which has none. That of
/// another number is only hidden.
fn has_no_sign(e: &Expr) -> bool {
    has_symbol(e) || has_func(e, Func::ExpPolar)
}

/// The error of a step that needs the sign of `e`.
pub(super) fn undecided(e: &Expr) -> Error {
    UNKNOWN.set(Some(e.clone()).filter(has_no_sign));
    not_impl(format!("{}{e}", MESSAGES[0]))
}

/// [`undecided`] for the sign `sign(e)` of a parameter.
pub(super) fn undecided_result(sign: &Expr) -> Error {
    UNKNOWN.set(match sign.node() {
        Node::Func(Func::Sign, a) => Some(a[0].clone()).filter(has_no_sign),
        _ => None,
    });
    not_impl(format!("{}{sign}", MESSAGES[1]))
}

/// Whether `error` says that a step needs the sign of a parameter, which no
/// other way to do the same step can find either.
pub(super) fn is_undecided(error: &Error) -> bool {
    UNKNOWN.with_borrow(Option::is_some)
        && matches!(error, Error::NotImplemented(m) if MESSAGES.iter().any(|s| m.starts_with(s)))
}

fn known_sign(e: &Expr) -> Option<i64> {
    if positive(e) == Some(true) {
        Some(1)
    } else if negative(e) == Some(true) {
        Some(-1)
    } else if zero(e) == Some(true) {
        Some(0)
    } else {
        None
    }
}

/// The sign of `e`, also where only its factors show it: `1/(t + 1) - 1` is
/// negative for a positive `t`.
pub(super) fn sign_of(c: &Context, e: &Expr) -> Option<i64> {
    if let Some(sign) = known_sign(e) {
        return Some(sign);
    }
    if !is_add(e) || c.free_symbols(e).is_empty() {
        return None;
    }
    let sign = c
        .factor(&c.together_(e), &[])
        .ok()
        .and_then(|f| known_sign(&f));
    let _ = crate::build::take_pending_error();
    sign
}

/// A real parameter expression without a known sign on which `e`, the
/// coefficient of a leading term, depends so that it can vanish or change its
/// sign for a whole range of values: `p` in `Abs(p) - p`.
fn switch(c: &Context, e: &Expr) -> Option<Expr> {
    let open = |u: &Expr| {
        (facts(u).extended_real() == Some(true) && !u.args().is_empty() || is_symbol(u))
            && facts(u).real() == Some(true)
            && sign_of(c, u).is_none()
    };
    post_order(std::slice::from_ref(e))
        .iter()
        .find_map(|n| match n.node() {
            Node::Func(Func::Abs | Func::Sign | Func::Heaviside, a) if open(&a[0]) => {
                Some(a[0].clone())
            }
            Node::Func(Func::Min | Func::Max, a) if a.len() == 2 => {
                Some(c.sub_(&a[0], &a[1])).filter(open)
            }
            _ => None,
        })
}

/// An error if the leading coefficient `coeff` may vanish for a range of the
/// parameters, so that another term leads there.
fn check_coefficient(c: &Context, coeff: &Expr) -> Result<()> {
    if known_sign(coeff).is_some() {
        return Ok(());
    }
    for factor in c.make_mul_args(coeff) {
        let base = c.as_base_exp(&factor).0;
        if is_add(&base)
            && let Some(u) = switch(c, &base)
        {
            return Err(undecided(&u));
        }
    }
    Ok(())
}

/// `sign(coeff)` for the coefficient of a term that grows without bound: the
/// limit is `oo` times that. For a coefficient that keeps moving between two
/// bounds it is the range of the signs, as in `x*sin(x)`.
pub(super) fn sign_of_coefficient(c: &Context, coeff: &Expr) -> Result<Expr> {
    use crate::calculus::accumbounds::{bounds, is_accum};
    if is_accum(coeff) {
        let (low, high) = bounds(coeff);
        if let (Some(low), Some(high)) = (known_sign(low), known_sign(high)) {
            return if low == high {
                Ok(c.int(low))
            } else {
                c.accum_new(&c.int(low), &c.int(high))
            };
        }
    }
    check_coefficient(c, coeff)?;
    c.func_r(Func::Sign, vec![coeff.clone()])
}

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

/// A parameter whose value decides the sign of an expression.
struct Boundary {
    parameter: Expr,
    /// Where the sign changes.
    at: Expr,
    /// 1 or -1 if the parameter and `at` are known to have that sign.
    side: i64,
}

fn boundary(c: &Context, e: &Expr) -> Option<Boundary> {
    let whole = c.factor(&c.together_(e), &[]).ok()?;
    let mut fallback = None;
    for factor in c.make_mul_args(&whole) {
        let base = c.as_base_exp(&factor).0;
        if known_sign(&base).is_some() || facts(&base).real() != Some(true) {
            continue;
        }
        for s in c.free_symbols_sorted(&base) {
            let Some(line) = c.linear_coeffs(&base, std::slice::from_ref(&s)) else {
                continue;
            };
            if zero(&line[0]) != Some(false) {
                continue;
            }
            let at = c.cancel_(&c.neg_(&c.div_(&line[1], &line[0]))).ok()?;
            let side = match known_sign(&s) {
                Some(side) if known_sign(&at) == Some(side) => side,
                None if facts(&s).extended_nonnegative().is_none()
                    && facts(&s).extended_nonpositive().is_none() =>
                {
                    0
                }
                _ => continue,
            };
            let number = c.free_symbols(&at).is_empty();
            let found = Boundary {
                parameter: s,
                at,
                side,
            };
            if number {
                return Some(found);
            }
            fallback.get_or_insert(found);
        }
    }
    fallback
}

struct Restore(usize);

impl Drop for Restore {
    fn drop(&mut self) {
        OPEN.set(self.0);
    }
}

/// The limit `l`, for which `error` came up, by the sign it needs: one value if
/// all signs have the same, and otherwise a `Piecewise`, but only if the limit
/// is not a step of another one (`inner`).
pub(super) fn by_cases(
    c: &Context,
    l: &Expr,
    deep: bool,
    inner: bool,
    error: Error,
) -> Result<Expr> {
    if !is_undecided(&error) || OPEN.get() >= CASES {
        return Err(error);
    }
    let Some(e) = UNKNOWN.with_borrow(Clone::clone) else {
        return Err(error);
    };
    let given = c.free_symbols(l);
    let variable = &l.args()[1];
    let known = |s: &Expr| given.contains(s) && s != variable;
    if !c.free_symbols(&e).iter().all(known) {
        return Err(error);
    }
    let Some(boundary) = boundary(c, &e) else {
        let _ = crate::build::take_pending_error();
        return Err(error);
    };
    let _restore = Restore(OPEN.replace(OPEN.get() + 1));
    let Boundary {
        parameter,
        at,
        side,
    } = &boundary;
    let t = c.new_dummy(None, &[(Fact::Positive, true)]);
    let more = if *side < 0 {
        c.sub_r(at, &t)?
    } else {
        c.add_r(vec![at.clone(), t.clone()])?
    };
    let more_back = if *side < 0 {
        c.sub_r(at, parameter)?
    } else {
        c.sub_r(parameter, at)?
    };
    // Towards zero a parameter with a sign keeps it.
    let (less, less_back) = if *side == 0 {
        (c.sub_r(at, &t)?, c.sub_r(at, parameter)?)
    } else {
        (
            c.div_r(at, &c.add_r(vec![c.one(), t.clone()])?)?,
            c.sub_r(&c.div_r(at, parameter)?, &c.one())?,
        )
    };
    let case = |value: &Expr, back: Option<&Expr>| -> Result<Option<Expr>> {
        let there = c.subs1(l, parameter, value)?;
        let found = if is_limit(&there) {
            c.asymptotic_limit_doit(&there, deep)?
        } else {
            there
        };
        if is_nan(&found) || crate::traverse::any_post_order(std::slice::from_ref(&found), is_limit)
        {
            return Ok(None);
        }
        let Some(back) = back.filter(|_| has(&found, &t)) else {
            return Ok(Some(found));
        };
        // `at/parameter - 1 > e` is the same as `parameter < at/(e + 1)`.
        let found = if *side != 0 && back == &less_back {
            c.replace_walk(&found, false, &mut |n: &Expr| {
                let Node::Compound(kind, sides) = n.node() else {
                    return Ok(None);
                };
                let (e, turned) = match &sides[..] {
                    [s, e] if *s == t && !has(e, &t) => (e, false),
                    [e, s] if *s == t && !has(e, &t) => (e, true),
                    _ => return Ok(None),
                };
                if positive(e) != Some(true) {
                    return Ok(None);
                }
                let end = c.div_r(at, &c.add_r(vec![e.clone(), c.one()])?)?;
                let pair = match kind {
                    Compound::Equality => [parameter, &end],
                    k if k.is_relational() && (*side > 0) != turned => [&end, parameter],
                    k if k.is_relational() => [parameter, &end],
                    _ => return Ok(None),
                };
                c.relational(*kind, pair[0], pair[1]).map(Some)
            })?
        } else {
            found
        };
        let found = c.subs1(&found, &t, back)?;
        if is_piecewise(&found) {
            Ok(Some(found))
        } else {
            c.cancel_(&found).map(Some)
        }
    };
    let values = [
        (&more, Some(&more_back)),
        (at, None),
        (&less, Some(&less_back)),
    ];
    let mut found = vec![];
    for (value, back) in values {
        match case(value, back) {
            Ok(Some(value)) => found.push(value),
            // `Mod(x, a)` has no value for `a = 0`.
            Err(e)
                if !matches!(
                    exc(&e),
                    Exc::NotImpl | Exc::Pole | Exc::Value | Exc::Type | Exc::ZeroDiv
                ) =>
            {
                return Err(e);
            }
            _ => {
                let _ = crate::build::take_pending_error();
                return Err(error);
            }
        }
    }
    let [more, equal, less] = &found[..] else {
        return Err(error);
    };
    // The value at the boundary can be that of a formula beside it.
    let there = |v: &Expr| v == equal || c.subs1(v, parameter, at).is_ok_and(|v| v == *equal);
    let (joins_more, joins_less) = (there(more), there(less));
    if more == less && joins_more {
        return Ok(more.clone());
    }
    if inner {
        return Err(error);
    }
    let relation = |kind| c.relational(kind, parameter, at);
    let above = if *side < 0 {
        [Compound::StrictLessThan, Compound::LessThan]
    } else {
        [Compound::StrictGreaterThan, Compound::GreaterThan]
    };
    let truth = c.boolean(true);
    let pairs = if more == less {
        vec![
            (equal.clone(), relation(Compound::Equality)?),
            (more.clone(), truth),
        ]
    } else if joins_more {
        vec![(more.clone(), relation(above[1])?), (less.clone(), truth)]
    } else if joins_less {
        vec![(more.clone(), relation(above[0])?), (less.clone(), truth)]
    } else {
        vec![
            (more.clone(), relation(above[0])?),
            (equal.clone(), relation(Compound::Equality)?),
            (less.clone(), truth),
        ]
    };
    let value = c.piecewise_fold(&c.piecewise(pairs, true), Some(true))?;
    if is_piecewise(&value) && value.args().len() > PIECES {
        return Err(error);
    }
    Ok(value)
}
