//! `special_denom`: the special part of the denominator.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::order::{INF, ord_sub, order_at};
use crate::prde::logderiv::parametric_log_deriv;
use crate::risch::basics::{derivation, frac_in};
use crate::risch::laurent::recognize_log_derivative;
use crate::risch::poly as P;
use crate::risch::{Case, DiffExt, RResult, not_impl, value_error};

/// The `case` argument: `'auto'` (`None`) or a case name.
pub(crate) fn case_arg(de: &DiffExt, case: Option<&str>) -> RResult<Result<Case, String>> {
    Ok(match case {
        None | Some("auto") => Ok(de.case),
        Some(s) => Case::from_name(s).ok_or_else(|| s.to_string()),
    })
}

/// An integer of SymPy (`Q == 1`, `n = min(n, m)`).
pub(crate) fn as_i64(e: &Expr) -> Option<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// `-ba(v)/bd(v)/a(v)` for a value `v` of the first generator.
fn neg_ratio_at(c: &Context, a: &Poly, ba: &Poly, bd: &Poly, v: &Expr) -> RResult<Expr> {
    let na = P::eval(c, ba, v)?;
    let nd = P::eval(c, bd, v)?;
    let av = P::eval(c, a, v)?;
    Ok(c.div_(&c.div_(&c.neg_(&na), &nd), &av))
}

/// Sharpen a special-denominator order in the possible-cancellation case.
/// Shared by the ordinary (Section 6.2) and parametric (Section 7.1) RDEs.
pub(crate) fn special_denom_cancel_bound(
    c: &Context,
    a: &Poly,
    ba: &Poly,
    bd: &Poly,
    n: i64,
    de: &mut DiffExt,
    case: Case,
) -> RResult<i64> {
    let t = de.t.clone();
    let divisor = if case == Case::Exp {
        P::poly1(c, &t, &t)?
    } else {
        P::poly1(c, &c.add_(vec![c.pow_(&t, &c.int(2)), c.one()]), &t)?
    };
    let dcoeff = P::quo(c, &de.d, &divisor)?;
    if case == Case::Exp {
        let r = neg_ratio_at(c, a, ba, bd, &c.zero())?;
        return de.with_decrement(|de| -> RResult<i64> {
            let lt = de.t.clone();
            let (aa, ad) = frac_in(c, &r, &lt, false, false)?;
            let (ea, ed) = frac_in(c, &P::ex(c, &dcoeff), &lt, false, false)?;
            Ok(match parametric_log_deriv(c, &aa, &ad, &ea, &ed, de)? {
                Some((q, m, _)) if as_i64(&q) == Some(1) => as_i64(&m).map_or(n, |m| n.min(m)),
                _ => n,
            })
        });
    }
    // Extract the real and imaginary parts at the CURRENT (hypertangent)
    // level without introducing I into the coefficient domain.
    let (betaa, alphaa, alphad) =
        crate::prde::denom::real_imag(c, &P::neg(c, ba), &P::mul(c, bd, a)?, &t)?;
    let alpha = c.div_(&P::ex(c, &alphaa), &P::ex(c, &alphad));
    let beta = c.div_(&P::ex(c, &betaa), &P::ex(c, &alphad));
    de.with_decrement(|de| -> RResult<i64> {
        let lt = de.t.clone();
        let (aa, ad) = frac_in(c, &alpha, &lt, false, false)?;
        let (ba, bd) = frac_in(c, &beta, &lt, false, false)?;
        let (ea, ed) = frac_in(c, &P::ex(c, &dcoeff), &lt, false, false)?;
        if recognize_log_derivative(c, &P::mul(c, &P::poly_int(c, 2, &lt)?, &ba)?, &bd, de, None)? {
            if let Some((q, m, _)) = parametric_log_deriv(c, &aa, &ad, &ea, &ed, de)? {
                if as_i64(&q) == Some(1) {
                    if let Some(m) = as_i64(&m) {
                        if m % 2 == 0 {
                            return Ok(n.min(m / 2));
                        }
                    }
                }
            }
        }
        Ok(n)
    })
}

/// `special_denom(a, ba, bd, ca, cd, DE, case)`: `(A, B, C, 1/h)`.
#[allow(clippy::too_many_arguments)]
pub fn special_denom(
    c: &Context,
    a: &Poly,
    ba: &Poly,
    bd: &Poly,
    ca: &Poly,
    cd: &Poly,
    de: &mut DiffExt,
    case: Option<&str>,
) -> RResult<(Poly, Poly, Poly, Poly)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let case = case_arg(de, case)?;
    let p = match case {
        Ok(Case::Exp) => P::poly1(c, &t, &t)?,
        Ok(Case::Tan) => P::poly1(c, &c.add_(vec![c.pow_(&t, &c.int(2)), c.one()]), &t)?,
        Ok(Case::Primitive | Case::Base) => {
            let b = P::quo(c, &P::to_field(c, ba)?, bd)?;
            let cc = P::quo(c, &P::to_field(c, ca)?, cd)?;
            return Ok((a.clone(), b, cc, P::poly_int(c, 1, &t)?));
        }
        Ok(other @ (Case::OtherLinear | Case::OtherNonlinear)) => {
            return Err(not_impl(format!(
                "The {} case is not implemented in special_denom().",
                other.name()
            )));
        }
        Err(s) => return Err(bad_case(&s)),
    };
    let case = case.unwrap();
    let nb = ord_sub(order_at(c, ba, &p, &t)?, order_at(c, bd, &p, &t)?);
    let nc = ord_sub(order_at(c, ca, &p, &t)?, order_at(c, cd, &p, &t)?);
    let mut n = 0.min(ord_sub(nc, 0.min(nb)));
    if nb == 0 {
        n = special_denom_cancel_bound(c, a, ba, bd, n, de, case)?;
    }
    let big_n = 0.max(-nb).max(ord_sub(n, nc));
    let big_n = if big_n >= INF / 2 { 0 } else { big_n };
    let pn_big = P::pow(c, &p, big_n as usize);
    let pn = P::pow(c, &p, (-n) as usize);
    let aa = P::mul(c, a, &pn_big)?;
    let b1 = P::mul(c, ba, &P::quo(c, &pn_big, bd)?)?;
    let dp = P::quo(c, &derivation(c, &p, de, false)?, &p)?;
    let b2 = P::mul(
        c,
        &P::mul(c, &P::mul(c, &P::poly_int(c, n, &t)?, a)?, &dp)?,
        &pn_big,
    )?;
    let b = P::add(c, &b1, &b2)?;
    let cc = P::quo(c, &P::mul(c, &P::mul(c, ca, &pn_big)?, &pn)?, cd)?;
    let _ = ts;
    Ok((aa, b, cc, pn))
}

fn bad_case(s: &str) -> crate::risch::RischError {
    value_error(format!(
        "case must be one of {{'exp', 'tan', 'primitive', 'base', 'other_linear', 'other_nonlinear'}}, not {s}."
    ))
}
