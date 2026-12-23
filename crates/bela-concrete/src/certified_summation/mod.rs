//! Opt-in exact Gosper antidifferences and finite-support Zeilberger recurrences.
//! The checker does not call either producer or infer equality via simplify.

mod algebra;
mod checker;
mod closed_form;
mod producer;
mod term;

use num_traits::{Signed, Zero};
use bela_core::{Context, Expr, Node};
use bela_polytools::prelude::GosperContext;

use algebra::{Answer, P, Ring, rational, scalar, to_expr};
use term::Term;

const MAX_ORDER: usize = 3;
const MAX_START: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Domain,
    Budget,
    NoResult,
    Invalid(&'static str),
}

#[derive(Clone, Debug)]
pub struct Ratio {
    pub numerator: Expr,
    pub denominator: Expr,
}

#[derive(Clone, Debug)]
pub struct Telescoper {
    /// Ascending shifts, sum_i coefficients[i](n) * S(n+i) = 0.
    pub coefficients: Vec<Expr>,
    /// Consecutive values starting at zero, up to start + order (exclusive).
    pub initial: Vec<Expr>,
    /// Polynomial multiplier of the deterministic regular factorial base.
    pub witness: Expr,
    /// R(n,k) = certificate / original summand on the generic domain.
    pub ratio: Ratio,
}

pub(crate) use closed_form::definite;
pub use checker::{check_gosper, check_zeilberger};

fn symbols(cx: &Context, term: &Expr, vars: &[&Expr]) -> Answer<()> {
    cx.check_owned(term).map_err(|_| Failure::Domain)?;
    for (i, &var) in vars.iter().enumerate() {
        cx.check_owned(var).map_err(|_| Failure::Domain)?;
        if !matches!(var.node(), Node::Symbol(_))
            || !bela_core::assume::commutes(var)
            || vars[..i].contains(&var)
        {
            return Err(Failure::Domain);
        }
    }
    Ok(())
}

fn shift_quotient(r: &Ring<'_>, term: &Term) -> Answer<(P, P)> {
    let (p, q) = term.kernel.ratio(&term.kernel, r, 0, 0, 1)?;
    Ok((
        r.product(&p, &r.shift(&term.weight, 0, 1))?,
        r.product(&q, &term.weight)?,
    ))
}

/// Return an antidifference multiplier R(k). The exact claim is local:
/// (R F)(k+1) - (R F)(k) = F(k) on the common non-pole factorial domain.
pub fn gosper(cx: &Context, term: &Expr, k: &Expr) -> Answer<Ratio> {
    symbols(cx, term, &[k])?;
    let vars = [k];
    let r = Ring::new(&vars);
    let t = Term::parse(&r, term, 0)?;
    let (p, q) = shift_quotient(&r, &t)?;
    let (p, q) = p.cancel(&q).map_err(|_| Failure::Budget)?;
    let shift = cx.div_(&r.expr(cx, &p), &r.expr(cx, &q));
    let got = cx
        .gosper_bounded_ratio(&shift, k)
        .map_err(|_| Failure::Budget)?
        .ok_or(Failure::NoResult)?;
    let (numerator, denominator) = cx.as_numer_denom(&got);
    let proof = Ratio {
        numerator,
        denominator,
    };
    check_gosper(cx, term, k, &proof)?;
    Ok(proof)
}

/// Sums the canonical natural support over integer k, with n >= 0.
/// Returns only a recurrence that passed identity, boundary and initial checks.
pub fn zeilberger(cx: &Context, term: &Expr, n: &Expr, k: &Expr) -> Answer<Telescoper> {
    symbols(cx, term, &[n, k])?;
    let vars = [n, k];
    let r = Ring::new(&vars);
    let t = Term::parse(&r, term, 1)?;
    t.kernel.finite_domain()?;
    // Also admit order zero (e.g. an identically vanishing finite sum).
    for order in 0..=MAX_ORDER {
        let result = producer::solve(&r, &t, order);
        let (coefficients, witness) = match result {
            Ok(Some(result)) => result,
            Ok(None) | Err(Failure::Domain) => continue,
            Err(e) => return Err(e),
        };
        let Some(start) = start(&r, &coefficients[order]) else {
            continue;
        };
        let initial = (0..start + order)
            .map(|j| Ok(to_expr(cx, &t.kernel.sum(&t.weight, j as i64)?)))
            .collect::<Answer<_>>()?;
        let ratio = certificate_ratio(&r, &t, order, &witness)?;
        let cert = Telescoper {
            coefficients: coefficients.iter().map(|p| r.expr(cx, p)).collect(),
            initial,
            witness: r.expr(cx, &witness),
            ratio: Ratio {
                numerator: r.expr(cx, &ratio.0),
                denominator: r.expr(cx, &ratio.1),
            },
        };
        check_zeilberger(cx, term, n, k, &cert)?;
        return Ok(cert);
    }
    Err(Failure::NoResult)
}

fn certificate_ratio(r: &Ring<'_>, term: &Term, order: usize, witness: &P) -> Answer<(P, P)> {
    let (_, h) = term.kernel.bases(order as i64);
    let (p, q) = h.ratio(&term.kernel, r, 1, 0, 0)?;
    Ok((r.product(witness, &p)?, r.product(&q, &term.weight)?))
}

/// Prove that the leading coefficient has no zeros on the tail. If a
/// translation to y=n-start gives weakly same-sign coefficients and a
/// strictly nonzero constant, the sign cannot change for y >= 0.
fn start(r: &Ring<'_>, p: &P) -> Option<usize> {
    (0..=MAX_START).find(|&j| {
        let shifted = r.shift(p, 0, j as i64);
        let c = shifted.constant();
        let c = scalar(&c);
        !c.is_zero()
            && shifted
                .terms
                .values()
                .all(|q| scalar(q).is_positive() == c.is_positive())
    })
}

#[cfg(test)]
mod tests;
