//! The poles of functions at points with symbols for integers, such as those of
//! `gamma(z)` at `-n`. A series of such a function doesn't show its pole.

use bela_core::assume::{Fact, ask};
use bela_core::hash::ExprMap;

use super::*;

/// `e` with its poles at `x = 0` in a form whose series shows them: quotients
/// of gamma functions as such, and the gamma functions reflected to the right
/// half-plane where the number of the pole is symbolic. An error where the
/// point can be a pole or not, or where the function has no such form.
pub(super) fn shown(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    let args = sympy_args(e);
    if args.is_empty() || !has(e, x) {
        return Ok(e.clone());
    }
    // The reciprocal gamma function is entire.
    let entire = |e: &Expr| matches!(e.node(), Node::Func(Func::Gamma | Func::Factorial, _));
    if let Node::Pow([base, power]) = e.node()
        && entire(base)
        && matches!(power.as_number(), Some(v) if v.is_negative())
    {
        return Ok(e.clone());
    }
    let new = args
        .iter()
        .map(|a| shown(c, a, x))
        .collect::<Result<Vec<_>>>()?;
    let e = if new == args {
        e.clone()
    } else {
        c.rebuild(e.node(), new)?
    };
    if let Some(gammas) = as_gammas(c, &e, x)? {
        return shown(c, &gammas, x);
    }
    let e = reflected(c, &e, x)?;
    if has_undecided_pole(c, &e, x)? {
        return Err(undecided(&e));
    }
    Ok(e)
}

fn undecided(e: &Expr) -> Error {
    Error::NotImplemented(format!(
        "the residue at a point that can be a pole or not: {}",
        Excerpt(e)
    ))
}

/// The function `e` by gamma functions, where one of these can have a pole at
/// `x = 0`.
fn as_gammas(c: &Context, e: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let Node::Func(f, a) = e.node() else {
        return Ok(None);
    };
    let gamma = |u: &Expr| c.func_(Func::Gamma, vec![u.clone()]);
    let next = |u: &Expr| c.add_(vec![u.clone(), c.one()]);
    let quotient = |above: &[Expr], below: &[Expr]| {
        c.div_(
            &c.mul_(above.iter().map(gamma).collect()),
            &c.mul_(below.iter().map(gamma).collect()),
        )
    };
    // The arguments of the gamma functions with the poles, and the form.
    let (poles, form) = match (f, &a[..]) {
        (Func::Beta, [a, b]) => {
            let sum = c.add_(vec![a.clone(), b.clone()]);
            let above = vec![a.clone(), b.clone()];
            let form = quotient(&above, &[sum]);
            (above, form)
        }
        (Func::RisingFactorial | Func::FallingFactorial | Func::Binomial, [u, k]) => {
            // A polynomial in `u`.
            if facts(k).integer() == Some(true)
                && (*f == Func::Binomial || facts(k).nonnegative() == Some(true))
            {
                return Ok(None);
            }
            let (above, below) = if *f == Func::RisingFactorial {
                (c.add_(vec![u.clone(), k.clone()]), vec![u.clone()])
            } else {
                let rest = next(&c.sub_(u, k));
                let counted = (*f == Func::Binomial).then(|| next(k));
                (next(u), [rest].into_iter().chain(counted).collect())
            };
            let form = quotient(std::slice::from_ref(&above), &below);
            (vec![above], form)
        }
        (Func::Lowergamma, [s, t]) if !has(t, x) => {
            let upper = c.func_(Func::Uppergamma, vec![s.clone(), t.clone()]);
            (vec![s.clone()], c.sub_(&gamma(s), &upper))
        }
        (Func::Harmonic, [u]) => {
            let digamma = c.func_(Func::Polygamma, vec![c.zero(), next(u)]);
            let form = c.add_(vec![digamma, c.special(Special::EulerGamma)]);
            (vec![next(u)], form)
        }
        (Func::Catalan, [_]) => {
            let form = c.rewrite(e, crate::rewrite::Target::Gamma { piecewise: false })?;
            let half = c.add_(vec![a[0].clone(), c.half()]);
            (vec![half], form)
        }
        _ => return Ok(None),
    };
    let mut found = false;
    for u in &poles {
        found |= can_be_pole(c, u, x)?;
    }
    Ok(found.then_some(form))
}

/// Whether `u`, which has `x`, can be one of the integers 0, -1, ... at
/// `x = 0`: it is one, or takes such values for the integers that its symbols
/// stand for. A symbol for any number is generic.
fn can_be_pole(c: &Context, u: &Expr, x: &Expr) -> Result<bool> {
    if !has(u, x) {
        return Ok(false);
    }
    let at = c.expand_r(&c.subs1(u, x, &c.zero())?)?;
    let pole = |v: &Expr| matches!(v.as_number(), Some(Number::Integer(n)) if n.is_zero() || n.is_negative());
    if at.as_number().is_some() {
        return Ok(pole(&at));
    }
    Ok(samples(c, &at).iter().flatten().any(pole))
}

/// The gamma and polygamma functions reflected where they have a pole at `x = 0`
/// that their series doesn't show.
fn reflected(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    let e = e.clone();
    let Node::Func(f, a) = e.node() else {
        return Ok(e);
    };
    let (argument, order) = match f {
        Func::Gamma => (a[0].clone(), None),
        Func::Factorial => (c.add_(vec![a[0].clone(), c.one()]), None),
        Func::Digamma => (a[0].clone(), Some(0)),
        Func::Polygamma => match a[0].as_number() {
            Some(Number::Integer(m)) => (a[1].clone(), m.to_i64()),
            _ => return Ok(e),
        },
        _ => return Ok(e),
    };
    let at = c.subs1(&argument, x, &c.zero())?;
    if !has(&argument, x) || facts(&at).integer() != Some(true) {
        return Ok(e);
    }
    // The series of the gamma function itself knows these.
    if *f == Func::Gamma && at.as_number().is_some() {
        return Ok(e);
    }
    if facts(&at).nonpositive() != Some(true) {
        // At `n >= 0` only `n = 0` is a pole.
        if facts(&at).nonnegative() == Some(true) {
            return Ok(e);
        }
        return Err(undecided(&e));
    }
    let pi = c.special(Special::Pi);
    let beyond = c.sub_(&c.one(), &argument);
    let turned = |f: Func, u: &Expr| -> Result<Expr> {
        let shift = c.expand_r(&c.sub_(u, &at))?;
        Ok(c.func_(f, vec![c.mul_(vec![pi.clone(), shift])]))
    };
    let Some(order) = order else {
        // gamma(u)*gamma(1 - u) = pi/sin(pi*u)
        let sign = c.pow_(&c.int(-1), &c.neg_(&at));
        let below = c.mul_(vec![
            turned(Func::Sin, &argument)?,
            c.func_(Func::Gamma, vec![beyond]),
        ]);
        return Ok(c.div_(&c.mul_(vec![sign, pi.clone()]), &below));
    };
    // polygamma(m, u) = (-1)**m*polygamma(m, 1 - u) - diff(pi*cot(pi*u), (u, m))
    let u = c.dummy(Some("u"), &[], None)?;
    let mut poles = c.mul_(vec![pi.clone(), turned(Func::Cot, &u)?]);
    for _ in 0..order {
        poles = c.diff1(&poles, &u)?;
    }
    let sign = c.int(if order % 2 == 0 { 1 } else { -1 });
    let regular = c.func_(Func::Polygamma, vec![c.int(order), beyond]);
    Ok(c.sub_(
        &c.mul_(vec![sign, regular]),
        &c.subs1(&poles, &u, &argument)?,
    ))
}

/// Whether `e` itself, not a part of it, can have a pole at `x = 0` that its
/// series doesn't show.
fn has_undecided_pole(c: &Context, e: &Expr, x: &Expr) -> Result<bool> {
    // What becomes 0 at a pole of `e`.
    let (at, inverse) = match e.node() {
        Node::Func(f, a) => {
            // These have poles where one of their arguments is 0, -1, ...
            let arguments: Vec<Expr> = match (f, &a[..]) {
                (Func::Hyper, _) => crate::build::hyper_node::hyper_parts(a).1.to_vec(),
                (Func::Harmonic, [u, _]) => vec![c.add_(vec![u.clone(), c.one()])],
                (Func::Zeta, [_, u]) => vec![u.clone()],
                (Func::Lerchphi, [_, _, u]) => vec![u.clone()],
                (Func::Appellf1, [_, _, _, u, _, _]) => vec![u.clone()],
                (Func::Lowergamma, [u, _]) => vec![u.clone()],
                (Func::Betainc | Func::BetaincRegularized, [u, v, from, to]) => {
                    let mut ends = vec![];
                    if zero(from) != Some(false) {
                        ends.push(u.clone());
                    }
                    if zero(&c.sub_(to, &c.one())) != Some(false) {
                        ends.push(v.clone());
                    }
                    ends
                }
                _ => vec![],
            };
            for u in arguments {
                if can_be_pole(c, &u, x)? {
                    return Ok(true);
                }
            }
            (c.subs1(e, x, &c.zero())?, false)
        }
        Node::Pow([base, power])
            if matches!(power.as_number(), Some(v) if v.is_negative())
                && post_order(std::slice::from_ref(base)).iter().any(
                    |n| matches!(n.node(), Node::Func(_, a) if a.iter().any(|a| has(a, x))),
                ) =>
        {
            (c.subs1(base, x, &c.zero())?, true)
        }
        _ => return Ok(false),
    };
    let pole = |v: &Option<Expr>| match v {
        Some(v) if inverse => zero(v) == Some(true),
        Some(v) => infinite(v) == Some(true) || is_nan(v) || has_illegal(v),
        None => !inverse,
    };
    // Where the point is surely a pole, the series shows it.
    if pole(&Some(at.clone())) {
        return Ok(false);
    }
    Ok(samples(c, &at).iter().filter(|v| pole(v)).count() > 1)
}

/// `e` with integers for the symbols that stand for integers, as far as their
/// assumptions allow them: some with each sign, and not close to 0, where a
/// single point can be an exception. `None` where `e` has no value.
fn samples(c: &Context, e: &Expr) -> Vec<Option<Expr>> {
    const FACTS: [Fact; 6] = [
        Fact::Positive,
        Fact::Negative,
        Fact::Zero,
        Fact::Even,
        Fact::Prime,
        Fact::Composite,
    ];
    let allowed = |symbol: &Expr, number: &Expr| {
        FACTS
            .iter()
            .all(|f| ask(symbol, *f).is_none_or(|known| ask(number, *f) == Some(known)))
    };
    let symbols: Vec<Expr> = c
        .free_symbols_sorted(e)
        .into_iter()
        .filter(|s| facts(s).integer() == Some(true))
        .collect();
    if symbols.is_empty() {
        return vec![];
    }
    let mut found = vec![];
    for sign in [1, -1] {
        for turn in 0..12_i64 {
            // Different numbers for different symbols.
            let numbers: ExprMap<Expr> = (0_i64..)
                .zip(&symbols)
                .map(|(k, s)| (s.clone(), c.int(sign * (7 + (turn * (2 * k + 1) + k) % 12))))
                .collect();
            if numbers.iter().any(|(s, n)| !allowed(s, n)) {
                continue;
            }
            let value = crate::subs::xreplace(std::slice::from_ref(e), &numbers);
            let failed = crate::build::take_pending_error().is_some();
            found.push(value.ok().filter(|_| !failed).map(|mut v| v.remove(0)));
        }
    }
    found
}
