//! Exponential times a sine or cosine and a rational function. Split the
//! trigonometric factor into exponentials, divide the polynomials, then
//! integrate each simple pole separately.

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::number::Number;
use bela_polytools::prelude::{
    PolyApiContext as _, PolyApiDivisionContext as _, PolyApiRepresentationContext as _,
    PolyMoreContext as _,
};

fn rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn slope(c: &crate::Context, arg: &Expr, x: &Expr) -> Option<Expr> {
    let (a, dep) = c.indep_mul(arg, x);
    (dep == *x && rational(&a) && !a.is_zero()).then_some(a)
}

/// Bound the degree before asking for a dense polynomial, even on an
/// input whose exponent would not fit the polynomial kernel's indices.
fn degree_bound(e: &Expr, x: &Expr, budget: u32, depth: u32) -> Option<u32> {
    if depth == 0 {
        return None;
    }
    let degree = match e.node() {
        Node::Symbol(_) if e == x => 1,
        Node::Add(a) => a.iter().try_fold(0, |d, e| {
            Some(d.max(degree_bound(e, x, budget, depth - 1)?))
        })?,
        Node::Mul(a) => a.iter().try_fold(0u32, |d, e| {
            let left = budget.checked_sub(d)?;
            Some(d + degree_bound(e, x, left, depth - 1)?)
        })?,
        Node::Pow([base, exp]) => {
            let n = u32::try_from(exp.as_number()?.as_integer()?.to_i64()?).ok()?;
            degree_bound(base, x, budget, depth - 1)?.checked_mul(n)?
        }
        _ if rational(e) => 0,
        _ => return None,
    };
    (degree <= budget).then_some(degree)
}

pub(super) fn integrate(c: &crate::Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let Node::Mul(args) = f.node() else {
        return Ok(None);
    };
    let mut rate = None;
    let (mut sin, mut cos) = (None, None);
    let mut rest = Vec::new();
    for factor in args.iter() {
        match factor.node() {
            Node::Func(Func::Exp, a) if rate.is_none() => rate = slope(c, &a[0], x),
            Node::Func(Func::Sin, a) if sin.is_none() => sin = slope(c, &a[0], x),
            Node::Func(Func::Cos, a) if cos.is_none() => cos = slope(c, &a[0], x),
            _ => {
                rest.push(factor.clone());
                continue;
            }
        }
        // Don't drop a trigonometric or exponential factor we couldn't parse.
        if match factor.node() {
            Node::Func(Func::Exp, _) => rate.is_none(),
            Node::Func(Func::Sin, _) => sin.is_none(),
            _ => cos.is_none(),
        } {
            return Ok(None);
        }
    }
    let Some(rate) = rate else { return Ok(None) };
    let single = match (&sin, &cos) {
        (Some(b), None) => Some((b, Func::Sin)),
        (None, Some(b)) => Some((b, Func::Cos)),
        _ => None,
    };
    if let Some((b, trig)) = single
        && let Some(found) = with_polynomial(c, &rest, x, &rate, b, trig)?
    {
        return Ok(Some(found));
    }
    let (frequency, sine, scale) = match (sin, cos) {
        (Some(b), None) => (b, true, c.half()),
        (None, Some(b)) => (b, false, c.half()),
        (Some(b), Some(d)) if b == d => {
            (c.mul_(vec![c.int(2), b]), true, c.rat(1.into(), 4.into()))
        }
        _ => return Ok(None),
    };
    let i = c.imaginary_unit();
    let scale = if sine { c.div(&scale, &i)? } else { scale };
    let r = c.mul_(rest);
    if crate::order::node_count(&r) > 100.0 {
        return Ok(None);
    }
    // Initial bounded case: rational coefficients, and two distinct nonreal
    // poles of a quadratic. In particular there is no pole on the real line.
    let (p, q) = c.as_numer_denom(&r);
    if degree_bound(&q, x, 2, 32).is_none() || degree_bound(&p, x, 8, 32).is_none() {
        return Ok(None);
    }
    let Some(q) = c.as_poly_opt(&q, std::slice::from_ref(x))? else {
        return Ok(None);
    };
    if c.poly_degree(&q, 0) != Some(2) {
        return Ok(None);
    }
    let [a0, a1, a2] = [0, 1, 2].map(|j| c.poly_nth(&q, &[j]));
    if ![&a0, &a1, &a2].into_iter().all(rational) {
        return Ok(None);
    }
    let disc = c.add_(vec![
        c.pow_(&a1, &c.int(2)),
        c.mul_(vec![c.int(-4), a0, a2.clone()]),
    ]);
    if facts(&disc).negative() != Some(true) {
        return Ok(None);
    }
    let Some(p) = c.as_poly_opt(&p, std::slice::from_ref(x))? else {
        return Ok(None);
    };
    let Some(degree @ 0..=8) = c.poly_degree(&p, 0) else {
        return Ok(None);
    };
    if !(0..=degree).all(|j| rational(&c.poly_nth(&p, &[j as usize]))) {
        return Ok(None);
    }
    let (part, remainder) = c.poly_div(&p, &q)?;
    let b0 = c.poly_nth(&remainder, &[0]);
    let b1 = c.poly_nth(&remainder, &[1]);
    let sqrt_d = c.sqrt(&disc)?;
    let mut poles = Vec::new();
    for delta in [sqrt_d.clone(), c.neg_(&sqrt_d)] {
        let root = c.div(
            &c.add2_(&c.neg_(&a1), &delta),
            &c.mul_(vec![c.int(2), a2.clone()]),
        )?;
        let residue = c.div(
            &c.add2_(&b0, &c.mul_(vec![b1.clone(), root.clone()])),
            &delta,
        )?;
        if !residue.is_zero() {
            poles.push((root, residue));
        }
    }
    let omega = c.mul_(vec![i, frequency]);
    let mut sum = Vec::new();
    for sign in [1, -1] {
        let lambda = c.add2_(&rate, &c.mul_(vec![c.int(sign), omega.clone()]));
        let mut terms = Vec::new();
        if let Some(degree) = c.poly_degree(&part, 0) {
            // Solve V' + lambda*V = part, from the highest degree down.
            let mut next = c.zero();
            let mut v = Vec::new();
            for j in (0..=degree).rev() {
                let coefficient = c.poly_nth(&part, &[j as usize]);
                next = c.div(
                    &c.sub(&coefficient, &c.mul_(vec![c.int(j + 1), next]))?,
                    &lambda,
                )?;
                v.push(c.mul_(vec![next.clone(), c.pow_(x, &c.int(j))]));
            }
            terms.push(c.mul_(vec![
                c.exp1(&c.mul_(vec![lambda.clone(), x.clone()])),
                c.add_(v),
            ]));
        }
        for (root, residue) in &poles {
            let u = c.sub(x, root)?;
            let z = c.mul_(vec![c.neg_(&lambda), u.clone()]);
            // -E1(z) - log(z) is entire, so the cuts of the two terms
            // cancel. Adding log(x-r) restores the simple pole and stays
            // continuous as x varies on the real line (r is nonreal).
            // This is the Ei primitive with its branch constant corrected.
            let e1 = c.func(Func::Expint, &[c.one(), z.clone()])?;
            let k = c.add_(vec![c.log1(&u), c.neg_(&e1), c.neg_(&c.log1(&z))]);
            terms.push(c.mul_(vec![
                residue.clone(),
                c.exp1(&c.mul_(vec![lambda.clone(), root.clone()])),
                k,
            ]));
        }
        let weight = if sine && sign == -1 {
            c.neg_(&scale)
        } else {
            scale.clone()
        };
        sum.push(c.mul_(vec![weight, c.add_(terms)]));
    }
    Ok(Some(c.add_(sum)))
}

/// The degrees for which the general methods take seconds, or give up.
const DEGREES: std::ops::RangeInclusive<i64> = 12..=200;

/// The integral of `p*exp(rate*x)*trig(b*x)` for a polynomial `p` of a high
/// degree, the product of `factors`: a part of `V*exp(lambda*x)` where
/// `lambda = rate + I*b` and `V' + lambda*V = p`.
fn with_polynomial(
    c: &crate::Context,
    factors: &[Expr],
    x: &Expr,
    rate: &Expr,
    b: &Expr,
    trig: Func,
) -> Result<Option<Expr>> {
    let p = c.mul_(factors.to_vec());
    if degree_bound(&p, x, *DEGREES.end() as u32, 32).is_none() {
        return Ok(None);
    }
    let Some(p) = c.as_poly_opt(&p, std::slice::from_ref(x))? else {
        return Ok(None);
    };
    let Some(degree) = c.poly_degree(&p, 0).filter(|d| DEGREES.contains(d)) else {
        return Ok(None);
    };
    let square = |e: &Expr| c.pow_(e, &c.int(2));
    let size = c.add2_(&square(rate), &square(b));
    let (u, v) = (c.div(rate, &size)?, c.neg_(&c.div(b, &size)?));
    let times = |a: &Expr, b: &Expr| c.mul_(vec![a.clone(), b.clone()]);
    let exp = c.exp1(&times(rate, x));
    let [sin, cos] = [Func::Sin, Func::Cos].map(|f| c.func_(f, vec![times(b, x)]));
    let (mut re, mut im) = (c.zero(), c.zero());
    let mut terms = vec![];
    for j in (0..=degree).rev() {
        let next = c.int(-(j + 1));
        let given = c.poly_nth(&p, &[j as usize]);
        let (g, h) = (c.add2_(&given, &times(&next, &re)), times(&next, &im));
        re = c.sub_(&times(&g, &u), &times(&h, &v));
        im = c.add2_(&times(&g, &v), &times(&h, &u));
        let power = c.pow_(x, &c.int(j));
        let (of_sin, of_cos) = if trig == Func::Sin {
            (re.clone(), im.clone())
        } else {
            (c.neg_(&im), re.clone())
        };
        for (k, f) in [(of_sin, &sin), (of_cos, &cos)] {
            terms.push(c.mul_(vec![k, power.clone(), exp.clone(), f.clone()]));
        }
    }
    Ok(Some(c.add_(terms)))
}
