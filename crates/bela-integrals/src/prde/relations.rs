//! Linear relations over the rational numbers between elements of the tower,
//! and what they decide: whether an exponential or a logarithm is new.
//!
//! By the structure theorems (Bronstein, "Symbolic Integration I", 2nd ed.,
//! section 9.3; M. Karr, "Summation in finite terms", 1981), over a tower of
//! exponentials `t_i = exp(a_i)` and logarithms `t_j = log(b_j)`
//!
//! - `exp(a)` is algebraic if and only if `Da = sum(r_i*Da_i) +
//!   sum(r_j*Db_j/b_j)` for rational `r`, that is, if `a - sum(r_i*a_i) -
//!   sum(r_j*t_j)` is constant;
//! - `log(b)` is algebraic if and only if `Db/b` is such a sum, that is, if a
//!   power of `b` is a constant times a product of powers of the `t_i` and
//!   `b_j`.
//!
//! The first is a linear system and the second one a comparison of
//! factorizations. Neither needs a derivative.
use bela_polytools::poly::Poly;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::risch::basics::big_expr;
use crate::risch::poly as P;
use crate::risch::{RResult, not_impl};
use crate::traverse::post_order;

pub(super) fn undecided(what: &str) -> crate::risch::RischError {
    not_impl(format!("linear relations in the tower: {what}"))
}

/// The value of a rational coefficient.
pub(crate) fn rational_value(c: &Context, k: &Expr) -> Option<BigRational> {
    let integer = |e: &Expr| match e.as_number() {
        Some(Number::Integer(i)) => Some(i.to_big()),
        _ => None,
    };
    match k.as_number() {
        Some(Number::Integer(_) | Number::Rational(_)) => {
            let (n, d) = c.as_numer_denom(k);
            Some(BigRational::new(integer(&n)?, integer(&d)?))
        }
        _ => None,
    }
}

/// The rational number `k` as an expression.
pub(crate) fn rational(c: &Context, k: &BigRational) -> Expr {
    c.div_(
        &big_expr(c, k.numer().clone()),
        &big_expr(c, k.denom().clone()),
    )
}

/// The equations over the rational numbers for `sum(u_j*row[j]) = 0`. The
/// entries are rational functions of the monomials and constants, which count
/// as independent: each power product has its own equation.
pub(super) fn relations(c: &Context, rows: &[Vec<Expr>]) -> RResult<Vec<Vec<BigRational>>> {
    let mut out = vec![];
    for row in rows {
        let used: Vec<usize> = (0..row.len()).filter(|&j| !row[j].is_zero()).collect();
        if used.is_empty() {
            continue;
        }
        let mut parts = vec![];
        for &j in &used {
            let (n, d) = c.as_numer_denom(&row[j]);
            parts.extend([n, d]);
        }
        // A list of numbers has no generator.
        let one = c.dummy(Some("u"), &[], None)?;
        parts.push(one);
        let Some(polys) = c.parallel_polys(&parts, &[])? else {
            return Err(undecided("an entry is no rational function"));
        };
        let inverse = |g: &Expr| {
            matches!(g.node(), Node::Pow([_, n])
                if crate::assume::facts(n).negative() == Some(true))
        };
        if polys[0].gens.iter().any(inverse) {
            return Err(undecided("an entry is no rational function"));
        }
        let entry = |k: usize| (&polys[2 * k], &polys[2 * k + 1]);
        let mut common: Poly = entry(0).1.clone();
        for k in 1..used.len() {
            common = P::lcm(c, &common, entry(k).1)?;
        }
        let mut equations: std::collections::BTreeMap<Vec<usize>, Vec<BigRational>> =
            Default::default();
        for (k, &j) in used.iter().enumerate() {
            let (n, d) = entry(k);
            let whole = P::mul(c, n, &P::exquo(c, &common, d)?)?;
            for (monomial, k) in c.poly_as_dict(&whole) {
                let Some(k) = rational_value(c, &k) else {
                    return Err(undecided("a coefficient is not rational"));
                };
                equations
                    .entry(monomial)
                    .or_insert_with(|| vec![BigRational::zero(); row.len()])[j] = k;
            }
        }
        out.extend(equations.into_values());
    }
    Ok(out)
}

/// A basis of the solutions of the homogeneous system `rows`.
pub(super) fn nullspace(rows: Vec<Vec<BigRational>>, unknowns: usize) -> Vec<Vec<BigRational>> {
    // Reduced rows, each with the column of its pivot.
    let mut reduced: Vec<(usize, Vec<BigRational>)> = vec![];
    for mut row in rows {
        for (p, r) in &reduced {
            if !row[*p].is_zero() {
                let k = row[*p].clone();
                for (e, q) in row.iter_mut().zip(r) {
                    *e -= &k * q;
                }
            }
        }
        let Some(p) = row.iter().position(|e| !e.is_zero()) else {
            continue;
        };
        let inverse = row[p].recip();
        for e in &mut row {
            *e *= &inverse;
        }
        for (_, r) in &mut reduced {
            if !r[p].is_zero() {
                let k = r[p].clone();
                for (e, q) in r.iter_mut().zip(&row) {
                    *e -= &k * q;
                }
            }
        }
        reduced.push((p, row));
        if reduced.len() == unknowns {
            return vec![];
        }
    }
    (0..unknowns)
        .filter(|j| reduced.iter().all(|(p, _)| p != j))
        .map(|free| {
            let mut v = vec![BigRational::zero(); unknowns];
            v[free] = BigRational::one();
            for (p, r) in &reduced {
                v[*p] = -r[free].clone();
            }
            v
        })
        .collect()
}

/// The `r` with `target = sum(r_i*basis_i)` for the solutions `v` of
/// `v_0*target + sum(v_i*basis_i) = 0`: `None` where there is none.
fn solved_for_the_first(solutions: &[Vec<BigRational>]) -> RResult<Option<Vec<BigRational>>> {
    match solutions {
        [] => Ok(None),
        [v] if !v[0].is_zero() => Ok(Some(v[1..].iter().map(|k| -k / &v[0]).collect())),
        // The monomials of the tower would not be independent.
        _ => Err(undecided("the tower is not transcendental")),
    }
}

/// `e` minus its value at a point of the monomials `ts`, for every `e`: 0 only
/// for a constant.
fn without_constants(c: &Context, es: &[Expr], ts: &[Expr]) -> RResult<Vec<Expr>> {
    const POINTS: [i64; 4] = [2, 3, -7, 11];
    'points: for first in POINTS {
        let at = ts
            .iter()
            .enumerate()
            .map(|(i, t)| (t.clone(), c.int(first + 6 * i as i64)))
            .collect();
        let mut out = vec![];
        for e in es {
            let value = c.xreplace_one(e, &at);
            let failed = crate::build::take_pending_error().is_some();
            if failed || crate::undefined(&value) {
                continue 'points;
            }
            out.push(c.sub_(e, &value));
        }
        return Ok(out);
    }
    Err(undecided("no regular point"))
}

/// The rational `r` for which `target - sum(r_i*basis_i)` is constant.
pub(super) fn equal_up_to_constants(
    c: &Context,
    target: &Expr,
    basis: &[Expr],
    ts: &[Expr],
) -> RResult<Option<Vec<BigRational>>> {
    let mut all = vec![target.clone()];
    all.extend(basis.iter().cloned());
    let rows = [without_constants(c, &all, ts)?];
    solved_for_the_first(&nullspace(relations(c, &rows)?, all.len()))
}

/// The rational `r` for which `target/prod(basis_i**r_i)` is constant.
pub(super) fn equal_up_to_factors(
    c: &Context,
    target: &Expr,
    basis: &[Expr],
    ts: &[Expr],
) -> RResult<Option<Vec<BigRational>>> {
    let unknowns = basis.len() + 1;
    let mut factors: Vec<(Expr, Vec<BigRational>)> = vec![];
    for (j, e) in std::iter::once(target).chain(basis).enumerate() {
        let (n, d) = c.as_numer_denom(e);
        for (part, sign) in [(n, 1), (d, -1)] {
            if !ts.iter().any(|t| crate::has(&part, t)) {
                continue;
            }
            for (q, k) in c.factor_list(&part, &[])?.1 {
                if !ts.iter().any(|t| crate::has(&q, t)) {
                    continue;
                }
                let Some(k) = rational_value(c, &k.expr(c)) else {
                    return Err(undecided("a factor with a symbolic power"));
                };
                let same = |p: &Expr| *p == q || c.expand_(&c.add2_(p, &q)).is_zero();
                let at = factors
                    .iter()
                    .position(|(p, _)| same(p))
                    .unwrap_or_else(|| {
                        factors.push((q, vec![BigRational::zero(); unknowns]));
                        factors.len() - 1
                    });
                factors[at].1[j] += k * BigRational::from_integer(sign.into());
            }
        }
    }
    let rows = factors.into_iter().map(|(_, r)| r).collect();
    solved_for_the_first(&nullspace(rows, unknowns))
}

/// Whether the constants among `es` are only rational numbers, symbols, and
/// exponentials and logarithms, so that the elements are rational functions
/// over the rational numbers for certain. Roots and `I` have relations of
/// their own, and more factors over the constants than over the numbers.
pub(super) fn has_plain_constants(es: &[Expr]) -> bool {
    post_order(es).iter().all(|e| match e.node() {
        Node::Special(s) => matches!(s, Special::E | Special::Pi),
        Node::Number(n) => matches!(n, Number::Integer(_) | Number::Rational(_)),
        Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
        Node::Pow([_, n]) => matches!(n.as_number(), Some(Number::Integer(_))),
        Node::Func(f, _) => matches!(f, crate::Func::Exp | crate::Func::Log),
        _ => false,
    })
}
