//! The value of a definite integral by the place of a real parameter.
//!
//! The pieces of `Abs(Abs(x) - p)` end at `-p`, 0, and `p`. Which of them there
//! are between -1 and 1, and in which order, depends on the place of `p` among
//! -1, 0, and 1. One formula with `Min` and `Max` for all places is long, and it
//! has no value where an antiderivative is infinite at `p`, like `log(p - x)`.
//! In each cell between two neighboring places the order is known.
#[allow(unused_imports)]
use crate::prelude::*;

use super::has_illegal;
use crate::build::compare::is_comparable;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// The most places of the parameter.
const PLACES: usize = 6;

/// The real symbol of which all ends are linear functions, beside numbers.
fn parameter(c: &Context, ends: &[&Expr]) -> Option<Expr> {
    let mut found: Option<Expr> = None;
    for end in ends {
        if is_comparable(end) {
            continue;
        }
        let symbols = c.free_symbols(end);
        let [symbol] = &symbols.iter().cloned().collect::<Vec<_>>()[..] else {
            return None;
        };
        if found.as_ref().is_some_and(|s| s != symbol)
            || crate::assume::facts(symbol).real() != Some(true)
        {
            return None;
        }
        let line = c.linear_coeffs(end, std::slice::from_ref(symbol))?;
        if line.iter().any(|e| !is_comparable(e) || has_illegal(e)) {
            return None;
        }
        found = Some(symbol.clone());
    }
    found
}

/// Whether the function has no value somewhere, whatever the limits are.
fn is_undefined(abei: &[(Expr, Expr, Expr, usize)]) -> bool {
    abei.iter()
        .any(|(_, _, e, _)| matches!(e.node(), Node::Special(Special::NaN)))
}

/// The expressions of which `e` is made by `Min` and `Max`.
fn leaves<'a>(e: &'a Expr, found: &mut Vec<&'a Expr>) {
    if let Node::Func(Func::Min | Func::Max, a) = e.node()
        && !is_comparable(e)
    {
        for e in a.iter() {
            leaves(e, found);
        }
    } else if !found.contains(&e) {
        found.push(e);
    }
}

/// The numbers at which two of the ends meet, in order.
fn places(c: &Context, ends: &[&Expr], p: &Expr) -> Result<Option<Vec<Expr>>> {
    let mut found: Vec<Expr> = vec![];
    for (i, a) in ends.iter().enumerate() {
        for b in &ends[..i] {
            let difference = c.sub_(a, b);
            if has_illegal(&difference) || !c.has_free(&difference, p) {
                continue;
            }
            let Some(line) = c.linear_coeffs(&difference, std::slice::from_ref(p)) else {
                return Ok(None);
            };
            let at = c.neg_(&c.div_(&line[1], &line[0]));
            if !found.contains(&at) {
                found.push(at);
            }
        }
    }
    if found.len() > PLACES {
        return Ok(None);
    }
    let mut sorted: Vec<Expr> = vec![];
    for at in found {
        let mut i = 0;
        while i < sorted.len() {
            match (c.is_lt(&sorted[i], &at), c.is_lt(&at, &sorted[i])) {
                (Some(true), _) => i += 1,
                (_, Some(true)) => break,
                _ => return Ok(None),
            }
        }
        sorted.insert(i, at);
    }
    Ok(Some(sorted))
}

/// The integral from `lo` to `hi` of the `pieces` with the antiderivatives in
/// `abei`; None where the usual formula is as good, or the places aren't known.
pub(super) fn evaluate(
    c: &Context,
    pieces: &[(Expr, Expr)],
    abei: &[(Expr, Expr, Expr, usize)],
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
) -> Result<Option<Expr>> {
    if is_undefined(abei)
        || !is_comparable(lo)
        || !is_comparable(hi)
        || c.is_lt(lo, hi) != Some(true)
    {
        return Ok(None);
    }
    let mut ends: Vec<&Expr> = vec![lo, hi];
    for end in pieces.iter().flat_map(|(a, b)| [a, b]) {
        leaves(end, &mut ends);
    }
    let symbolic: Vec<&Expr> = ends.iter().copied().filter(|e| !is_comparable(e)).collect();
    if symbolic.is_empty() {
        return Ok(None);
    }
    let mut singular = false;
    for (_, _, e, _) in abei {
        // Also at a number: `Max(0, p)` comes to 0 for a negative `p`.
        for end in &ends {
            // A piece without an end is cut at the limits.
            if has_illegal(end) && *end != lo && *end != hi {
                continue;
            }
            singular = singular || has_illegal(&c.subs_(e, x, end)?);
        }
    }
    if !singular && symbolic.len() < 2 {
        return Ok(None);
    }
    let Some(p) = parameter(c, &ends) else {
        return Ok(None);
    };
    let Some(places) = places(c, &ends, &p)?.filter(|places| !places.is_empty()) else {
        return Ok(None);
    };
    // Beside all places `first - t` and `last + t` for a positive `t` are known
    // to be outside.
    let t = c.dummy(None, &[(crate::assume::Fact::Positive, true)], None)?;
    let mut pairs: Vec<(Expr, Expr)> = vec![];
    for cell in 0..=places.len() {
        let below = places.get(cell);
        let above = cell.checked_sub(1).map(|i| &places[i]);
        let one = c.one();
        let (sample, moved) = match (above, below) {
            (None, Some(first)) => (
                c.sub_(first, &one),
                Some((c.sub_(first, &t), c.sub_(first, &p))),
            ),
            (Some(last), None) => (
                c.add2_(last, &one),
                Some((c.add2_(last, &t), c.sub_(&p, last))),
            ),
            (Some(a), Some(b)) => (c.div_(&c.add2_(a, b), &c.int(2)), None),
            (None, None) => return Ok(None),
        };
        let mut at_sample: Vec<(Expr, &Expr)> = vec![];
        for end in &ends {
            at_sample.push((c.subs_(end, &p, &sample)?, *end));
        }
        let there = |e: &Expr| c.subs_(e, &p, &sample);
        let back = |e: &Expr| at_sample.iter().find(|(v, _)| v == e).map(|(_, end)| *end);
        let mut known = vec![];
        for (a, b) in pieces {
            let (a, b) = (there(a)?, there(b)?);
            // An empty piece.
            let b = if c.is_lt(&b, &a) == Some(true) {
                a.clone()
            } else {
                b
            };
            known.push((a, b));
        }
        let mut sum = vec![];
        for (a, b, i) in c.pw_done(&known, lo, hi) {
            let (Some(a), Some(b), true) = (back(&a), back(&b), i >= 0) else {
                return Ok(None);
            };
            let e = &abei[i as usize].2;
            sum.push(match &moved {
                Some((there, back)) if singular => {
                    let at = |e: &Expr| c.subs_(e, &p, there);
                    let value = c.eval_interval(&at(e)?, x, Some(&at(a)?), Some(&at(b)?))?;
                    c.subs_(&value, &t, back)?
                }
                _ => c.eval_interval(e, x, Some(a), Some(b))?,
            });
        }
        let value = divergent(&c.add_(sum));
        let condition = match below {
            Some(end) => c.relational(Compound::StrictLessThan, &p, end)?,
            None => c.special(Special::True),
        };
        match pairs.last_mut() {
            Some(last) if last.0 == value => last.1 = condition,
            _ => pairs.push((value, condition)),
        }
    }
    Ok(Some(c.piecewise(pairs, true)))
}

/// The integral between `lo` and `hi`, not both numbers and with `lo <= hi`,
/// where two pieces meet at a number at which an antiderivative has no value, as
/// `x*log(x)` at 0; else None.
pub(super) fn beside_a_number(
    c: &Context,
    pieces: &[(Expr, Expr)],
    abei: &[(Expr, Expr, Expr, usize)],
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
) -> Result<Option<Expr>> {
    if is_comparable(lo) && is_comparable(hi) {
        return Ok(None);
    }
    let infinite = |e: &Expr| {
        matches!(
            e.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    };
    let mut middle: Option<&Expr> = None;
    for end in pieces.iter().flat_map(|(a, b)| [a, b]) {
        if infinite(end) || middle == Some(end) {
            continue;
        }
        if middle.is_some() || !is_comparable(end) {
            return Ok(None);
        }
        middle = Some(end);
    }
    let Some(middle) = middle.filter(|_| !is_undefined(abei)) else {
        return Ok(None);
    };
    let mut singular = false;
    for (_, _, e, _) in abei {
        singular = singular || has_illegal(&c.subs_(e, x, middle)?);
    }
    let done = c.pw_done(pieces, &c.neg_oo(), &c.oo());
    let [(_, _, left), (_, _, right)] = &done[..] else {
        return Ok(None);
    };
    if !singular || *left < 0 || *right < 0 {
        return Ok(None);
    }
    let (left, right) = (&abei[*left as usize].2, &abei[*right as usize].2);
    // Positive distances tell where the ends are.
    let positive = || c.dummy(None, &[(crate::assume::Fact::Positive, true)], None);
    let (near, far) = (positive()?, positive()?);
    let value = |parts: &[(&Expr, &Expr, &Expr)], back: &[(&Expr, Expr)]| -> Result<Expr> {
        let mut sum = vec![];
        for (e, a, b) in parts {
            sum.push(c.eval_interval(e, x, Some(a), Some(b))?);
        }
        let mut total = divergent(&c.add_(sum));
        for (t, distance) in back {
            total = c.subs_(&total, t, distance)?;
        }
        Ok(total)
    };
    let below = |t: &Expr| c.sub_(middle, t);
    let above = |t: &Expr| c.add2_(middle, t);
    let length = || c.sub_(hi, lo);
    let together = c.add2_(&near, &far);
    let on_the_left = value(
        &[(left, &below(&together), &below(&near))],
        &[(&near, c.sub_(middle, hi)), (&far, length())],
    )?;
    let on_the_right = value(
        &[(right, &above(&near), &above(&together))],
        &[(&near, c.sub_(lo, middle)), (&far, length())],
    )?;
    let across = value(
        &[(left, &below(&near), middle), (right, middle, &above(&far))],
        &[(&near, c.sub_(middle, lo)), (&far, c.sub_(hi, middle))],
    )?;
    // A limit at the number itself, where the formulas of both of its sides have
    // no value.
    let to_the_middle = value(
        &[(left, &below(&near), middle)],
        &[(&near, c.sub_(middle, lo))],
    )?;
    let from_the_middle = value(
        &[(right, middle, &above(&far))],
        &[(&far, c.sub_(hi, middle))],
    )?;
    let mut pairs = vec![];
    for (end, there) in [(hi, to_the_middle), (lo, from_the_middle)] {
        if !is_comparable(end) && !has_illegal(&there) {
            pairs.push((there, c.relational(Compound::Equality, end, middle)?));
        }
    }
    // From the number to itself.
    if pairs.len() == 2 {
        let both = pairs.iter().map(|(_, at)| at.clone()).collect();
        pairs.insert(0, (c.zero(), c.and_or(true, both)?));
    }
    let at_most = |a: &Expr, b: &Expr| c.relational(Compound::LessThan, a, b);
    pairs.extend([
        (on_the_left, at_most(hi, middle)?),
        (on_the_right, at_most(middle, lo)?),
        (across, c.special(Special::True)),
    ]);
    Ok(Some(c.piecewise(pairs, true)))
}

/// `oo` for `oo + 1/p`: for each `p` the other terms are finite.
fn divergent(value: &Expr) -> Expr {
    let Node::Add(terms) = value.node() else {
        return value.clone();
    };
    let infinite: Vec<&Expr> = terms.iter().filter(|t| has_illegal(t)).collect();
    match infinite[..] {
        [t] if matches!(
            t.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        ) =>
        {
            t.clone()
        }
        _ => value.clone(),
    }
}
