//! `bound_degree`: a bound on the degree of the polynomial solutions.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Error;
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::special::{as_i64, case_arg};
use crate::prde::limited::limited_integrate;
use crate::prde::logderiv::{is_log_deriv_k_t_radical_in_field, parametric_log_deriv};
use crate::risch::basics::{PolyOrExpr, derivation_of, frac_in};
use crate::risch::poly as P;
use crate::risch::{Case, DiffExt, RResult, RischError, not_impl, value_error};

/// `max(a, b)` as Python computes it: `b` only when `b > a`.
pub(crate) fn max_expr(c: &Context, a: &Expr, b: &Expr) -> RResult<Expr> {
    match c.is_gt(b, a) {
        Some(true) => Ok(b.clone()),
        Some(false) => Ok(a.clone()),
        None => Err(Error::Type("cannot determine truth value of Relational".into()).into()),
    }
}

fn is_integer(e: &Expr) -> bool {
    matches!(e.as_number(), Some(crate::number::Number::Integer(_)))
}

/// `(za, zd), m = limited_integrate(...)`, with `NonElementaryIntegralException`
/// caught: `None` then.
fn limited_m(
    c: &Context,
    aa: &Poly,
    ad: &Poly,
    eta: &(Poly, Poly),
    de: &mut DiffExt,
) -> RResult<Option<Expr>> {
    match limited_integrate(c, aa, ad, std::slice::from_ref(eta), de) {
        Ok(Some((_, m))) => {
            if m.len() != 1 {
                return Err(value_error("Length of m should be 1"));
            }
            let m = P::ex(c, &m[0]);
            Ok(is_integer(&m).then_some(m))
        }
        Ok(None) => Ok(None),
        Err(RischError::NonElementary) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Select a maximum while preserving the selected operand's literal kind.
fn max_bound(
    c: &Context,
    a: &Expr,
    literal: &mut bool,
    b: &Expr,
    b_literal: bool,
) -> RResult<Expr> {
    if c.is_gt(b, a) == Some(true) {
        *literal = b_literal;
    }
    max_expr(c, a, b)
}

/// `bound_degree(a, b, cQ, DE, case, parametric)`: `n` with `deg(q) <= n`
/// for the solutions `q` of `a*Dq + b*q == c` (or of the parametric
/// problem with the right-hand sides `cQ`).
pub fn bound_degree(
    c: &Context,
    a: &Poly,
    b: &Poly,
    cq: &[Poly],
    de: &mut DiffExt,
    case: Option<&str>,
    parametric: bool,
) -> RResult<Expr> {
    Ok(bound_degree_with_kind(c, a, b, cq, de, case, parametric)?.0)
}

/// The degree bound and whether the selected source value is a Python int
/// literal (rather than a symbolic Integer). Internal solvers use its value.
pub fn bound_degree_with_kind(
    c: &Context,
    a: &Poly,
    b: &Poly,
    cq: &[Poly],
    de: &mut DiffExt,
    case: Option<&str>,
    parametric: bool,
) -> RResult<(Expr, bool)> {
    let case = case_arg(de, case)?;
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let da = P::deg_in(a, &t)?;
    let db = P::deg_in(b, &t)?;
    let dc = if parametric {
        let mut m = P::NEG_INF;
        for q in cq {
            m = m.max(P::deg_in(q, &t)?);
        }
        m
    } else {
        P::deg_in(&cq[0], &t)?
    };
    let lb = P::lc(c, &P::repoly(c, b, ts)?);
    let la = P::lc(c, &P::repoly(c, a, ts)?);
    let alpha = c.cancel(&c.div_(&c.neg_(&lb), &la), &[])?;
    let int = |n: i64| c.int(n);
    let mut literal = true;
    let n = match case {
        Ok(Case::Base) => {
            let mut n = int(0.max(dc - db.max(da - 1)));
            if db == da - 1 && is_integer(&alpha) {
                n = max_bound(c, &int(0), &mut literal, &alpha, false)?;
                n = max_bound(c, &n, &mut literal, &int(dc - db), true)?;
            }
            n
        }
        Ok(Case::Primitive) => {
            let mut n = if db > da {
                int(0.max(dc - db))
            } else {
                int(0.max(dc - da + 1))
            };
            let tprev = de.t_prev();
            let eta = frac_in(c, &P::ex(c, &de.d), &tprev, false, false)?;
            let t1 = t.clone();
            let alpha2 = alpha.clone();
            n = de.with_decrement(|de| -> RResult<Expr> {
                let lt = de.t.clone();
                let (alphaa, alphad) = frac_in(c, &alpha2, &lt, false, false)?;
                if db == da - 1 {
                    if let Some(m) = limited_m(c, &alphaa, &alphad, &eta, de)? {
                        n = max_bound(c, &n, &mut literal, &m, false)?;
                    }
                } else if db == da {
                    if let Some((aa, z)) =
                        is_log_deriv_k_t_radical_in_field(c, &alphaa, &alphad, de, None, None)?
                    {
                        if as_i64(&aa) == Some(1) {
                            let t1s = std::slice::from_ref(&t1);
                            let dz = derivation_of(c, &PolyOrExpr::Expr(z.clone()), de, false)?;
                            let s1 = P::mul(c, a, &P::repoly(c, &dz, t1s)?)?;
                            let s2 = P::mul(c, b, &P::poly(c, &z, t1s)?)?;
                            let lcs = P::lc(c, &P::add(c, &s1, &s2)?);
                            let beta = c.neg_(&c.div_(&lcs, &c.mul_(vec![z.clone(), P::lc(c, a)])));
                            let (betaa, betad) = frac_in(c, &beta, &lt, false, false)?;
                            if let Some(m) = limited_m(c, &betaa, &betad, &eta, de)? {
                                n = max_bound(c, &n, &mut literal, &m, false)?;
                            }
                        }
                    }
                }
                Ok(n)
            })?;
            n
        }
        Ok(Case::Exp) => {
            let mut n = int(0.max(dc - db.max(da)));
            if da == db {
                let tprev = de.t_prev();
                let dq = P::quo(c, &de.d, &P::poly1(c, &t, &t)?)?;
                let (etaa, etad) = frac_in(c, &P::ex(c, &dq), &tprev, false, false)?;
                let alpha2 = alpha.clone();
                n = de.with_decrement(|de| -> RResult<Expr> {
                    let lt = de.t.clone();
                    let (alphaa, alphad) = frac_in(c, &alpha2, &lt, false, false)?;
                    if let Some((aa, m, _)) =
                        parametric_log_deriv(c, &alphaa, &alphad, &etaa, &etad, de)?
                    {
                        if as_i64(&aa) == Some(1) {
                            n = max_bound(c, &n, &mut literal, &m, false)?;
                        }
                    }
                    Ok(n)
                })?;
            }
            n
        }
        Ok(Case::Tan | Case::OtherNonlinear) => {
            let delta = P::deg_in(&de.d, &t)?;
            let lam = P::lc(c, &de.d);
            let alpha = c.cancel(&c.div_(&alpha, &lam), &[])?;
            let mut n = int(0.max(dc - (da + delta - 1).max(db)));
            if db == da + delta - 1 && is_integer(&alpha) {
                n = max_bound(c, &int(0), &mut literal, &alpha, false)?;
                n = max_bound(c, &n, &mut literal, &int(dc - db), true)?;
            }
            n
        }
        Ok(Case::OtherLinear) => {
            return Err(not_impl(
                "The other_linear case is not implemented in bound_degree().",
            ));
        }
        Err(s) => return Err(bad_case(&s)),
    };
    Ok((n, literal))
}

fn bad_case(s: &str) -> RischError {
    value_error(format!(
        "case must be one of {{'exp', 'tan', 'primitive', 'base', 'other_linear', 'other_nonlinear'}}, not {s}."
    ))
}
