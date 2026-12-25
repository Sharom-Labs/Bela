//! Sums `Sum(f(n, k), (k, a, b(n)))` over the whole support of a
//! hypergeometric term.
//!
//! The formulas for infinite series and for antidifferences can fail at single
//! values of `n`. Here a closed form has to agree with directly added sums at
//! the first few `n`, and creative telescoping is tried when it doesn't.
//! Without assumptions on `n`, the closed form belongs to the nonnegative
//! integers only: for negative integers the sum runs over the indices between
//! `b` and `a`, and for other values it isn't defined.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// How many values of `n` are compared.
const SAMPLES: i64 = 6;
/// How many of these must agree at the end, before a closed form that fails
/// at the first ones is taken for the others.
const TAIL: usize = 4;

/// The answer for a definite sum.
pub(crate) enum Definite {
    /// The sum isn't of this kind.
    Other,
    Value(Expr),
    /// No closed form is right.
    Open,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsDefiniteContext {
    /// The sum if `b` has one symbol, which is in the hypergeometric term too.
    fn definite_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Definite>;
}

impl SummationsDefiniteContext for crate::Context {
    fn definite_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Definite> {
        let in_bound = self.free_symbols(b);
        let mut bound = in_bound.iter();
        let (Some(n), None) = (bound.next(), bound.next()) else {
            return Ok(Definite::Other);
        };
        let integer = |e: &Expr| e.as_number()?.as_integer()?.to_i64();
        let hypergeometric = |x: &Expr| {
            matches!(
                x.node(),
                Node::Func(
                    Func::Binomial | Func::Factorial | Func::Gamma | Func::RisingFactorial,
                    _
                )
            ) && has(x, i)
        };
        if n == i
            || integer(a).is_none_or(|a| a < 0)
            || !self.free_symbols(f).contains(n)
            || !post_order(std::slice::from_ref(f))
                .iter()
                .any(hypergeometric)
            || self
                .linear_coeffs(b, std::slice::from_ref(n))
                .is_none_or(|v| {
                    integer(&v[0]).is_none_or(|s| s < 1) || integer(&v[1]).is_none_or(|o| o < 0)
                })
        {
            return Ok(Definite::Other);
        }
        let known = facts(n);
        if known.integer() == Some(true) && known.nonnegative() == Some(true) {
            return over_naturals(self, f, i, a, b, n);
        }
        if known.integer() == Some(false) || known.nonnegative() == Some(false) {
            return Ok(Definite::Other);
        }
        if let Some(value) = everywhere(self, f, i, a, b, n)? {
            return Ok(Definite::Value(value));
        }
        let m = self.dummy(
            Some("n"),
            &[(Fact::Integer, true), (Fact::Nonnegative, true)],
            None,
        )?;
        let (g, top) = (self.subs_(f, n, &m)?, self.subs_(b, n, &m)?);
        let Definite::Value(value) = over_naturals(self, &g, i, a, &top, &m)? else {
            return Ok(Definite::Other);
        };
        if unevaluated(&value) || agreement(self, &g, i, a, &top, &m, &value)?.is_none() {
            return Ok(Definite::Other);
        }
        let condition = if known.integer() == Some(true) {
            self.relational(Compound::GreaterThan, n, &self.zero())?
        } else {
            self.contains_new(n, &self.set_singleton(Compound::Naturals0), true)?
        };
        let value = self.subs_(&value, &m, n)?;
        let held = self.sum1(f, i, a, b)?;
        self.piecewise_new(vec![(value, condition), (held, self.boolean(true))], true)
            .map(Definite::Value)
    }
}

/// The closed form for every `n`, where the other methods find one without
/// conditions that agrees with the directly added sums, also below zero.
fn everywhere(
    c: &crate::Context,
    f: &Expr,
    i: &Expr,
    a: &Expr,
    b: &Expr,
    n: &Expr,
) -> Result<Option<Expr>> {
    let Some(value) = held(c.eval_sum_symbolic(&c.expand_(f), i, a, b))? else {
        return Ok(None);
    };
    let conditional = |e: &Expr| matches!(e.node(), Node::Func(Func::Piecewise, _));
    if unevaluated(&value)
        || post_order(std::slice::from_ref(&value))
            .iter()
            .any(conditional)
    {
        return Ok(None);
    }
    let agreed = agreement(c, f, i, a, b, n, &value)?;
    let agrees = agreed.is_some_and(|all| all.iter().all(|(_, _, same)| *same));
    Ok((agrees && !denied_below_zero(c, f, i, (a, b), n, &value)?).then_some(value))
}

/// Whether the sum has another value than the closed form at an integer
/// `n < 0`. There `b` can be below `a - 1`, and the sum is then minus the one
/// over the indices between them.
fn denied_below_zero(
    c: &crate::Context,
    f: &Expr,
    i: &Expr,
    (a, b): (&Expr, &Expr),
    n: &Expr,
    value: &Expr,
) -> Result<bool> {
    let integer = |e: &Expr| e.as_number()?.as_integer()?.to_i64();
    let at = sample_parameters(c, f, i, n);
    let (f, value) = (c.xreplace_one(f, &at), c.xreplace_one(value, &at));
    let number = |e: &Expr| crate::numeric::complex_value_evalf_bounded(c, e, 64);
    for j in 1..=SAMPLES {
        crate::interrupt::check_work()?;
        let j = c.int(-j);
        let (Some(low), Some(high)) = (integer(a), integer(&c.subs_(b, n, &j)?)) else {
            return Ok(true);
        };
        let term = c.subs_(&f, n, &j)?;
        let (from, to, sign) = if high < low {
            (high + 1, low - 1, -1)
        } else {
            (low, high, 1)
        };
        let mut terms = vec![];
        for l in from..=to {
            terms.push(c.mul_(vec![c.int(sign), c.subs_(&term, i, &c.int(l))?]));
        }
        let there = c.doit(&c.subs_(&value, n, &j)?)?;
        if is_illegal(&there) {
            continue;
        }
        // Without a value on one side there is nothing to compare.
        if let (Some(wanted), Some(found)) = (number(&c.add_(terms)), number(&there))
            && wanted.is_finite()
            && found.is_finite()
            && (found - wanted)
                .norm()
                .partial_cmp(&(1e-9 * wanted.norm().max(1.0)))
                != Some(std::cmp::Ordering::Less)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Rational numbers for the symbols of `f` other than `i` and `n`.
fn sample_parameters(c: &crate::Context, f: &Expr, i: &Expr, n: &Expr) -> ExprMap<Expr> {
    let mut parameters: Vec<Expr> = c
        .free_symbols(f)
        .into_iter()
        .filter(|s| s != i && s != n)
        .collect();
    crate::order::ordered(&mut parameters);
    let mut at: ExprMap<Expr> = ExprMap::default();
    for (j, s) in parameters.into_iter().enumerate() {
        let known = facts(&s);
        let j = j as i64;
        let v = if known.integer() == Some(true) {
            c.int(SAMPLES + 3 + 2 * j)
        } else {
            c.rat((3 + 2 * j).into(), 7.into())
        };
        let below = known.negative() == Some(true) || known.nonpositive() == Some(true);
        let v = if below { c.neg_(&v) } else { v };
        at.insert(s.clone(), v);
    }
    at
}

fn unevaluated(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(crate::build::concrete::is_limits)
}

/// The sum for every integer `n >= 0`.
fn over_naturals(
    c: &crate::Context,
    f: &Expr,
    i: &Expr,
    a: &Expr,
    b: &Expr,
    n: &Expr,
) -> Result<Definite> {
    let value = c.eval_sum_symbolic(&c.expand_(f), i, a, b)?;
    let agreed = match &value {
        Some(v) if !unevaluated(v) => agreement(c, f, i, a, b, n, v)?,
        _ => None,
    };
    if let (Some(v), Some(agreed)) = (&value, &agreed)
        && agreed.iter().all(|(_, _, same)| *same)
    {
        return Ok(Definite::Value(v.clone()));
    }
    if let Some(v) = crate::certified_summation::definite(c, f, i, a, b, n)? {
        return Ok(Definite::Value(v));
    }
    let Some(value) = value else {
        return Ok(Definite::Open);
    };
    let Some(agreed) = agreed else {
        return Ok(Definite::Value(value));
    };
    if !agreed.iter().rev().take(TAIL).all(|(_, _, same)| *same) {
        return Ok(Definite::Open);
    }
    let mut cases = vec![];
    for (j, direct, same) in agreed {
        if !same {
            cases.push((direct, c.relational(Compound::Equality, n, &c.int(j))?));
        }
    }
    cases.push((value, c.boolean(true)));
    c.piecewise_new(cases, true).map(Definite::Value)
}

/// The directly added sums at the first `n` that the assumptions allow, and
/// whether the value agrees there, with the other symbols at rational
/// numbers. `None` if a sum has no numerical value.
#[allow(clippy::type_complexity)]
fn agreement(
    c: &crate::Context,
    f: &Expr,
    i: &Expr,
    a: &Expr,
    b: &Expr,
    n: &Expr,
    value: &Expr,
) -> Result<Option<Vec<(i64, Expr, bool)>>> {
    let at = sample_parameters(c, f, i, n);
    let (g, value) = (c.xreplace_one(f, &at), c.xreplace_one(value, &at));
    let number = |e: &Expr| crate::numeric::complex_value_evalf_bounded(c, e, 64);
    let from = i64::from(facts(n).positive() == Some(true));
    let mut out = vec![];
    for j in from..from + SAMPLES {
        crate::interrupt::check_work()?;
        let there = |e: &Expr| c.subs_(e, n, &c.int(j));
        let sum_of = |t: &Expr| -> Result<Expr> {
            let (low, high) = (a.clone(), there(b)?);
            let count = c.sub_(&high, &low);
            let Some(count) = count.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
                return Ok(c.special(Special::NaN));
            };
            let t = there(t)?;
            let mut terms = vec![];
            for l in 0..=count {
                terms.push(c.subs_(&t, i, &c.add_(vec![low.clone(), c.int(l)]))?);
            }
            Ok(c.add_(terms))
        };
        let direct = sum_of(&g)?;
        let Some(wanted) = number(&direct) else {
            return Ok(None);
        };
        let found = c.doit(&there(&value)?)?;
        let same = !is_illegal(&found)
            && (found == direct
                || number(&found)
                    .is_some_and(|z| (z - wanted).norm() < 1e-9 * wanted.norm().max(1.0)));
        let direct = if at.is_empty() { direct } else { sum_of(f)? };
        out.push((j, direct, same));
    }
    Ok(Some(out))
}
