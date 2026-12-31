//! The full parametric logarithmic derivative problem: every rational
//! combination of given elements of the tower that is the logarithmic
//! derivative of a radical over it.
//!
//! For `g_1, ..., g_r` in `K = C(x, t_1, ..., t_n)` the vectors `(c_1, ...,
//! c_r)` of rational numbers with `sum(c_i*g_i) = sum(e_j*Dq_j/q_j)`, `q_j` in
//! `K` and `e_j` rational, are a vector space. It is found one monomial at a
//! time from the top. With `t` the top monomial over `k`:
//!
//! - an irreducible `q` in `k[t]` that is normal gives `Dq/q` a simple pole
//!   there and nowhere else, with the residue 1. The candidates are therefore
//!   the irreducible factors of the denominators of the `g_i`;
//! - with `t` primitive, `sum(c_i*g_i) - sum(e_j*Dq_j/q_j)` must be the
//!   logarithmic derivative of a radical over `k`, so it is in `k`. With `t`
//!   an exponential it is that up to a multiple of `Dt/t`, which is in `k`;
//! - "is in `k`" is linear in the `c_i` and `e_j`. The solutions over the
//!   rational numbers are the unknowns of the same problem in `k`;
//! - in `C` itself a logarithmic derivative is 0.
//!
//! This is the problem of Bronstein, "Symbolic Integration I", 2nd ed.,
//! section 7.3, whose heuristic (`parametric_log_deriv_heu`) decides most
//! cases without a factorization. The treatment of several elements at once by
//! linear algebra over the constants follows C. G. Raab, "Definite
//! Integration in Differential Fields" (thesis, Linz, 2012), chapter 3.
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use super::relations::{nullspace, rational, relations, undecided};
use crate::error::Error;
use crate::expr::{Context, Expr, Node, Special};
use crate::hash::ExprSet;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::risch::basics::{big_expr, diff};
use crate::risch::poly as P;
use crate::risch::{Case, DiffExt, RResult};
use crate::traverse::post_order;
use bela_polytools::poly::Poly;

/// `sum(coefficients[i]*g_i)` is `sum(e*Dq/q)` over the `(q, e)` of `powers`.
#[derive(Clone, Debug)]
pub(crate) struct Combination {
    pub(crate) coefficients: Vec<BigRational>,
    pub(crate) powers: Vec<(Expr, BigRational)>,
}

/// A combination up to the element `rest` of the field reached so far.
struct Partial {
    found: Combination,
    rest: Expr,
}

/// Larger problems are left undecided.
const MOST_UNKNOWNS: usize = 60;

/// A basis of the combinations of `gs`, elements of the field at the working
/// level of `de`, that are logarithmic derivatives of radicals over it.
pub(crate) fn combinations(c: &Context, gs: &[Expr], de: &DiffExt) -> RResult<Vec<Combination>> {
    let (ds, ts) = de.up_to_level();
    let zero = BigRational::zero;
    let mut open: Vec<Partial> = gs
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let mut coefficients = vec![zero(); gs.len()];
            coefficients[i] = BigRational::one();
            let powers = vec![];
            Partial {
                found: Combination {
                    coefficients,
                    powers,
                },
                rest: g.clone(),
            }
        })
        .collect();
    let ds: Vec<Expr> = ds.iter().map(|d| P::ex(c, d)).collect();
    for i in (0..ts.len()).rev() {
        if !matches!(de.cases[i], Case::Base | Case::Primitive | Case::Exp) {
            return Err(undecided("only exponentials and logarithms are supported"));
        }
        let exponential = de.cases[i] == Case::Exp;
        open = without(c, open, &ds[..=i], &ts[..=i], exponential)?;
        if exponential {
            let rest = c.cancel(&c.div_(&ds[i], &ts[i]), &[])?;
            open.push(Partial {
                found: Combination {
                    coefficients: vec![zero(); gs.len()],
                    powers: vec![(ts[i].clone(), -BigRational::one())],
                },
                rest,
            });
        }
    }
    // What is left is constant.
    let columns: Vec<Expr> = open.iter().map(|p| p.rest.clone()).collect();
    let solutions = nullspace(relations(c, &[columns])?, open.len());
    let found = solutions
        .iter()
        .map(|v| combine(gs.len(), &open, v, &[]))
        .filter(|s| s.coefficients.iter().any(|k| !k.is_zero()))
        .collect();
    Ok(found)
}

/// The combinations of `open` that are free of the last monomial of `ts` up to
/// logarithmic derivatives.
fn without(
    c: &Context,
    open: Vec<Partial>,
    ds: &[Expr],
    ts: &[Expr],
    exponential: bool,
) -> RResult<Vec<Partial>> {
    let t = &ts[ts.len() - 1];
    if open.iter().all(|p| !crate::has(&p.rest, t)) {
        return Ok(open);
    }
    let gens = std::slice::from_ref(t);
    let mut fractions = vec![];
    let mut candidates: Vec<Expr> = vec![];
    for p in &open {
        let (n, d) = c.as_numer_denom(&c.cancel(&p.rest, &[])?);
        for (q, _) in c.factor_list(&d, &[])?.1 {
            if crate::has(&q, t) && !(exponential && q == *t) && !candidates.contains(&q) {
                candidates.push(q);
            }
        }
        fractions.push((P::poly_field(c, &n, gens)?, P::poly_field(c, &d, gens)?));
    }
    if open.len() + candidates.len() > MOST_UNKNOWNS {
        return Err(undecided("too many unknowns"));
    }
    for q in &candidates {
        let mut dq = vec![];
        for (d, v) in ds.iter().zip(ts) {
            dq.push(c.mul_(vec![d.clone(), diff(c, q, v)?]));
        }
        let (n, d) = c.as_numer_denom(&c.cancel(&c.neg_(&c.div_(&c.add_(dq), q)), &[])?);
        fractions.push((P::poly_field(c, &n, gens)?, P::poly_field(c, &d, gens)?));
    }
    let mut common: Option<Poly> = None;
    for (_, d) in &fractions {
        common = Some(match common {
            None => d.clone(),
            Some(m) => P::lcm(c, &m, d)?,
        });
    }
    let common = common.expect("something is open");
    let mut parts = vec![];
    for (n, d) in &fractions {
        let whole = P::mul(c, n, &P::quo(c, &common, d)?)?;
        parts.push(P::div(c, &whole, &common)?);
    }
    // The remainders, and the quotients above the constant term, cancel.
    let top =
        |f: fn(&(Poly, Poly)) -> &Poly| parts.iter().map(|p| P::deg(f(p))).max().unwrap_or(-1);
    let mut rows = vec![];
    for j in 1..=top(|p| &p.0) {
        rows.push(parts.iter().map(|p| P::nth1(c, &p.0, j)).collect());
    }
    for j in 0..=top(|p| &p.1) {
        rows.push(parts.iter().map(|p| P::nth1(c, &p.1, j)).collect());
    }
    let count = open.first().map_or(0, |p| p.found.coefficients.len());
    let mut out = vec![];
    for v in nullspace(relations(c, &rows)?, parts.len()) {
        let terms = v
            .iter()
            .zip(&parts)
            .filter(|(k, _)| !k.is_zero())
            .map(|(k, p)| c.mul_(vec![rational(c, k), P::nth1(c, &p.0, 0)]))
            .collect();
        out.push(Partial {
            found: combine(count, &open, &v, &candidates),
            rest: c.cancel(&c.add_(terms), &[])?,
        });
    }
    Ok(out)
}

/// The combination with the coefficients `v`, first for the `open` ones and
/// then for the logarithmic derivatives of the `candidates`.
fn combine(count: usize, open: &[Partial], v: &[BigRational], candidates: &[Expr]) -> Combination {
    let mut coefficients = vec![BigRational::zero(); count];
    let mut powers: Vec<(Expr, BigRational)> = vec![];
    let mut add = |q: &Expr, e: BigRational| match powers.iter_mut().find(|(p, _)| p == q) {
        Some((_, old)) => *old += e,
        None => powers.push((q.clone(), e)),
    };
    for (p, k) in open.iter().zip(v) {
        if k.is_zero() {
            continue;
        }
        for (sum, a) in coefficients.iter_mut().zip(&p.found.coefficients) {
            *sum += a * k;
        }
        for (q, e) in &p.found.powers {
            add(q, e * k);
        }
    }
    for (q, e) in candidates.iter().zip(&v[open.len()..]) {
        add(q, e.clone());
    }
    powers.retain(|(_, e)| !e.is_zero());
    Combination {
        coefficients,
        powers,
    }
}

/// Whether the constants of `gs` may have a relation that polynomials over the
/// rational numbers don't see: roots, and more than one transcendental
/// constant of a kind.
fn constants_may_be_related(gs: &[Expr], ts: &[Expr]) -> bool {
    let mut kinds = [0; 2];
    let mut seen = ExprSet::default();
    for e in post_order(gs) {
        let is_constant = !ts.iter().any(|t| crate::has(&e, t));
        if !is_constant || !seen.insert(e.clone()) {
            continue;
        }
        match e.node() {
            Node::Special(Special::ImaginaryUnit) => return true,
            Node::Pow([_, n]) if !matches!(n.as_number(), Some(Number::Integer(_))) => return true,
            Node::Func(crate::Func::Exp, _) => kinds[0] += 1,
            Node::Func(crate::Func::Log, _) => kinds[1] += 1,
            Node::Func(..) => return true,
            _ => {}
        }
    }
    kinds.iter().any(|k| *k > 1)
}

/// `(n, m, v)` with the least `n > 0` such that `n*f == Dv/v + m*w`, or `None`
/// where there is none.
pub(crate) fn parametric_log_deriv_full(
    c: &Context,
    f: &Expr,
    w: &Expr,
    de: &DiffExt,
) -> RResult<Option<(Expr, Expr, Expr)>> {
    let gs = [f.clone(), w.clone()];
    let found = combinations(c, &gs, de)?;
    let Some(one) = found.first() else {
        let (ds, ts) = de.up_to_level();
        let mut all = gs.to_vec();
        all.extend(ds.iter().map(|d| P::ex(c, d)));
        if constants_may_be_related(&all, &ts) {
            return Err(undecided("the constants may be related"));
        }
        return Ok(None);
    };
    // A second one would make the monomial above algebraic.
    if found.len() > 1 || one.coefficients[0].is_zero() {
        return Err(undecided("the tower is not transcendental"));
    }
    let scale = |k: &BigRational| k / &one.coefficients[0];
    let m = -scale(&one.coefficients[1]);
    let powers: Vec<(Expr, BigRational)> = one
        .powers
        .iter()
        .map(|(q, e)| (q.clone(), scale(e)))
        .collect();
    let n = powers
        .iter()
        .map(|(_, e)| e.denom())
        .fold(m.denom().clone(), |a: BigInt, b| a.lcm(b))
        .abs();
    let whole = |k: BigRational| big_expr(c, (k * &n).to_integer());
    let v = c.mul_(
        powers
            .into_iter()
            .map(|(q, e)| c.pow_(&q, &whole(e)))
            .collect(),
    );
    if v.is_zero() {
        return Err(Error::InvalidArgument("the radical is zero".into()).into());
    }
    Ok(Some((big_expr(c, n.clone()), whole(m), v)))
}
