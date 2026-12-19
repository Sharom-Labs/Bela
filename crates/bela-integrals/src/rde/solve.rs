//! `solve_poly_rde`: the polynomial RDE `Dq + b*q == c` with a degree
//! bound, by the case of `deg(b)`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Error;
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::cancel::{cancel_exp, cancel_primitive};
use super::nocancel::{Equal, Small, no_cancel_b_large, no_cancel_b_small, no_cancel_equal};
use crate::risch::poly as P;
use crate::risch::{Case, DiffExt, RResult, not_impl, value_error};

/// `solve_poly_rde(b, c, n, DE)`.
pub fn solve_poly_rde(
    c: &Context,
    b: &Poly,
    cc: &Poly,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<Poly> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let db = P::deg_in(b, &t)?;
    let dd = P::deg_in(&de.d, &t)?;
    let bz = P::is_zero(c, b);
    let base = de.case == Case::Base;
    if !bz && (base || db > 0.max(dd - 1)) {
        return no_cancel_b_large(c, b, cc, n, de);
    }
    if (bz || db < dd - 1) && (base || dd >= 2) {
        return match no_cancel_b_small(c, b, cc, n, de)? {
            Small::Done(q) => Ok(q),
            Small::Reduce(h, b0, c0) => {
                let y = de.with_decrement(|de| -> RResult<Poly> {
                    let lt = de.t.clone();
                    let lts = std::slice::from_ref(&lt);
                    let (Some(b0), Some(c0)) = (b0, c0) else {
                        return Err(Error::Attribute(
                            "'NoneType' object has no attribute 'as_poly'".into(),
                        )
                        .into());
                    };
                    let b0 = P::repoly_opt(c, &b0, lts)?
                        .ok_or_else(|| value_error("b0 should be a non-Null value"))?;
                    let c0 = P::repoly_opt(c, &c0, lts)?
                        .ok_or_else(|| value_error("c0 should be a non-Null value"))?;
                    let y = solve_poly_rde(c, &b0, &c0, n, de)?;
                    Ok(P::repoly(c, &y, lts)?)
                })?;
                Ok(P::add(c, &h, &y)?)
            }
        };
    }
    if dd >= 2 && db == dd - 1 && !bz {
        let lb = P::lc(c, &P::repoly(c, b, ts)?);
        let ld = P::lc(c, &P::repoly(c, &de.d, ts)?);
        let bound = c.neg_(&c.div_(&lb, &ld));
        if super::lt(c, &bound, n)? {
            if !lb.is_constant() {
                return Err(Error::Type("Result should be a number".into()).into());
            }
            return match no_cancel_equal(c, b, cc, n, de)? {
                Equal::Done(q) => Ok(q),
                Equal::Reduce(h, m, cm) => {
                    let y = solve_poly_rde(c, b, &cm, &c.int(m), de)?;
                    Ok(P::add(c, &h, &y)?)
                }
            };
        }
    }
    if bz {
        return Err(not_impl(
            "Remaining cases for Poly (P)RDE are not yet implemented (is_deriv_in_field() required).",
        ));
    }
    match de.case {
        Case::Exp => cancel_exp(c, b, cc, n, de),
        Case::Primitive => cancel_primitive(c, b, cc, n, de),
        other => Err(not_impl(format!(
            "Other Poly (P)RDE cancellation cases are not yet implemented ({}).",
            other.name()
        ))),
    }
}
