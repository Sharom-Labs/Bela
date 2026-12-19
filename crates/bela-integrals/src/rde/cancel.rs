//! The polynomial RDE `Dq + b*q == c` with cancellation, `b` in `k`: the
//! primitive and hyperexponential cases.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::special::as_i64;
use super::{lt, risch_de};
use crate::prde::logderiv::{is_log_deriv_k_t_radical_in_field, parametric_log_deriv};
use crate::risch::basics::{derivation, frac_in};
use crate::risch::poly as P;
use crate::risch::{DiffExt, RResult, RischError, not_impl};

/// `Poly(sa/sd*t**m, t, expand=False)`.
fn term(c: &Context, sa: &Poly, sd: &Poly, t: &Expr, m: i64) -> RResult<Poly> {
    let e = c.mul_(vec![
        c.div_(&P::ex(c, sa), &P::ex(c, sd)),
        c.pow_(t, &c.int(m)),
    ]);
    Ok(P::poly1_noexpand(c, &e, t)?)
}

/// `c -= b*stm + derivation(stm, DE)`.
fn reduce(c: &Context, cc: &Poly, b: &Poly, stm: &Poly, de: &mut DiffExt) -> RResult<Poly> {
    let s = P::add(c, &P::mul(c, b, stm)?, &derivation(c, stm, de, false)?)?;
    Ok(P::sub(c, cc, &s)?)
}

// Soundness of the "index == 1" stops below (T0722 follow-up). Both
// functions assume, past the stop, that b is not a logarithmic derivative
// of k* (cancel_primitive: b != Dz/z; cancel_exp: b != Dz/z + m*Dt/t). The
// stop tests index 1 only, so it is sound exactly when the index returned is
// the least positive n with n*b = Du/u (plus m*Dt/t), not a multiple of it.
// It is, by induction on the tower:
//  * base: n*f = Du/u with u in C(x) forces f proper with simple poles and
//    residues r_i with n*r_i integers, and conversely; so the least n is the
//    lcm of the residue denominators, which is what is returned.
//  * primitive/exp level: f = Sum r_i*Dh_i/h_i + p with p in k (otherwise
//    None, rightly: Dh/h of a monic normal h is proper (primitive) or deg(h)*
//    Dt/t plus proper (exp)). The n that work for f are the common multiples
//    of the residue denominators and of the n that work for p (one level down
//    via is_log_deriv_k_t_radical_in_field, or parametric_log_deriv in the
//    exp case), a subgroup of Z, so the least is the lcm of the least ones.
//  * parametric_log_deriv_heu: every exit with a value fixes the ratio m/n
//    (a top coefficient of the polynomial parts, or a remainder modulo the
//    special and repeated factors, on which Dv/v vanishes), so the
//    solutions are j*(n0, m0) with j*(n0*f - m0*w) a log-derivative, and the
//    least j comes from the radical call one level down. The branch for f
//    and w both rational numbers takes v = 1; no other v exists because a v
//    in k with Dv/v a nonzero rational would make t = exp(int w) algebraic
//    over k, which the tower construction excludes. Its other exits are
//    None only on a proven contradiction, or NotImplemented.
// So the stop is exact; the remaining risk is a wrong residue or root
// computation, which every caller shares.

/// `cancel_primitive(b, c, n, DE)`.
pub fn cancel_primitive(
    c: &Context,
    b: &Poly,
    cc: &Poly,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<Poly> {
    let mut n = n.clone();
    let (ba, bd) = de.with_decrement(|de| -> RResult<(Poly, Poly)> {
        let lt0 = de.t.clone();
        let (ba, bd) = frac_in(c, &P::ex(c, b), &lt0, false, false)?;
        // The radical index is not the caller's polynomial degree bound.
        if let Some((nn, _z)) = is_log_deriv_k_t_radical_in_field(c, &ba, &bd, de, None, None)? {
            if as_i64(&nn) == Some(1) {
                return Err(not_impl(
                    "is_deriv_in_field() is required to  solve this problem.",
                ));
            }
        }
        Ok((ba, bd))
    })?;
    if P::is_zero(c, cc) {
        return Ok(cc.clone());
    }
    let t = de.t.clone();
    if lt(c, &n, &c.int(P::deg_in(cc, &t)?))? {
        return Err(RischError::NonElementary);
    }
    let mut q = P::poly_int(c, 0, &t)?;
    let mut cc = cc.clone();
    while !P::is_zero(c, &cc) {
        let m = P::deg_in(&cc, &t)?;
        if lt(c, &n, &c.int(m))? {
            return Err(RischError::NonElementary);
        }
        let lcc = P::lc(c, &cc);
        let (sa, sd) = de.with_decrement(|de| -> RResult<(Poly, Poly)> {
            let lt0 = de.t.clone();
            let (a2a, a2d) = frac_in(c, &lcc, &lt0, false, false)?;
            risch_de(c, &ba, &bd, &a2a, &a2d, de)
        })?;
        let stm = term(c, &sa, &sd, &t, m)?;
        q = P::add(c, &q, &stm)?;
        n = c.int(m - 1);
        cc = reduce(c, &cc, b, &stm, de)?;
    }
    Ok(q)
}

/// `cancel_exp(b, c, n, DE)`.
pub fn cancel_exp(c: &Context, b: &Poly, cc: &Poly, n: &Expr, de: &mut DiffExt) -> RResult<Poly> {
    let t = de.t.clone();
    let eta = P::ex(c, &P::quo(c, &de.d, &P::poly1(c, &t, &t)?)?);
    let (etaa, etad) = de.with_decrement(|de| -> RResult<(Poly, Poly)> {
        let lt0 = de.t.clone();
        let (etaa, etad) = frac_in(c, &eta, &lt0, false, false)?;
        let (ba, bd) = frac_in(c, &P::ex(c, b), &lt0, false, false)?;
        if let Some((a, _, _)) = parametric_log_deriv(c, &ba, &bd, &etaa, &etad, de)? {
            if as_i64(&a) == Some(1) {
                return Err(not_impl(
                    "is_deriv_in_field() is required to solve this problem.",
                ));
            }
        }
        Ok((etaa, etad))
    })?;
    if P::is_zero(c, cc) {
        return Ok(cc.clone());
    }
    let mut n = n.clone();
    if lt(c, &n, &c.int(P::deg_in(cc, &t)?))? {
        return Err(RischError::NonElementary);
    }
    let mut q = P::poly_int(c, 0, &t)?;
    let mut cc = cc.clone();
    while !P::is_zero(c, &cc) {
        let m = P::deg_in(&cc, &t)?;
        if lt(c, &n, &c.int(m))? {
            return Err(RischError::NonElementary);
        }
        let a1 = P::ex(c, b);
        let lcc = P::lc(c, &cc);
        let (sa, sd) = de.with_decrement(|de| -> RResult<(Poly, Poly)> {
            let lt0 = de.t.clone();
            let (a1a, a1d) = frac_in(c, &a1, &lt0, false, false)?;
            let a1a = P::add(
                c,
                &P::mul(c, &a1a, &etad)?,
                &P::mul(c, &P::mul(c, &etaa, &a1d)?, &P::poly_int(c, m, &lt0)?)?,
            )?;
            let a1d = P::mul(c, &a1d, &etad)?;
            let (a2a, a2d) = frac_in(c, &lcc, &lt0, false, false)?;
            risch_de(c, &a1a, &a1d, &a2a, &a2d, de)
        })?;
        let stm = term(c, &sa, &sd, &t, m)?;
        q = P::add(c, &q, &stm)?;
        n = c.int(m - 1);
        cc = reduce(c, &cc, b, &stm, de)?;
    }
    Ok(q)
}
