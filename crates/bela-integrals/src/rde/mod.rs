//! The Risch differential equation `Dy + f*y == g` (`sympy/integrals/rde.py`):
//!
//! 1. the normal part of the denominator of `y` ([`normal`]);
//! 2. its special part ([`special`]);
//! 3. a bound on the degree of the polynomial part ([`bound`]);
//! 4. the reduction to a polynomial equation ([`spde`]);
//! 5. its solutions of bounded degree ([`nocancel`], [`cancel`],
//!    [`solve`]).
//!
//! [`order`] has the orders at a polynomial and at infinity. Degree bounds
//! are expressions (an integer, `oo`, or a symbol in SymPy's tests).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod bound;
pub mod cancel;
pub mod nocancel;
pub mod normal;
pub mod order;
pub mod solve;
pub mod spde;
pub mod special;

use crate::error::Error;
use crate::expr::{Context, Expr, Special};
use bela_polytools::poly::Poly;

use super::risch::poly as P;
use super::risch::{DiffExt, RResult};

/// `a < b` for degree bounds, as Python's `if a < b` sees it.
pub(crate) fn lt(c: &Context, a: &Expr, b: &Expr) -> RResult<bool> {
    c.is_lt(a, b)
        .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()).into())
}

/// `0 <= m <= n` for an integer `m`.
pub(crate) fn in_range(c: &Context, m: i64, n: &Expr) -> RResult<bool> {
    if m < 0 {
        return Ok(false);
    }
    Ok(!lt(c, n, &c.int(m))?)
}

/// `oo`.
pub fn oo(c: &Context) -> Expr {
    c.special(Special::Infinity)
}

/// `rischDE(fa, fd, ga, gd, DE)`: `y` with `Dy + f*y == g`, as a fraction.
pub fn risch_de(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    ga: &Poly,
    gd: &Poly,
    de: &mut DiffExt,
) -> RResult<(Poly, Poly)> {
    // y = z/q changes both sides: Dz + (f - Dq/q)*z = q*g.
    let (q, (fa, fd)) = normal::weak_normalizer(c, fa, fd, de, None)?;
    let (ga, gd) = P::cancel(c, &P::mul(c, ga, &q)?, gd)?;
    let (a, (ba, bd), (ca, cd), hn) = normal::normal_denom(c, &fa, &fd, &ga, &gd, de)?;
    let (aa, b, cc, hs) = special::special_denom(c, &a, &ba, &bd, &ca, &cd, de, None)?;
    let n = match bound::bound_degree(c, &aa, &b, std::slice::from_ref(&cc), de, None, false) {
        Ok(n) => n,
        Err(super::risch::RischError::Err(Error::NotImplemented(_))) => oo(c),
        Err(e) => return Err(e),
    };
    let (b, cc, m, alpha, beta) = spde::spde(c, &aa, &b, &cc, &n, de)?;
    let y = if P::is_zero(c, &cc) {
        cc
    } else {
        solve::solve_poly_rde(c, &b, &cc, &m, de)?
    };
    Ok((
        P::add(c, &P::mul(c, &alpha, &y)?, &beta)?,
        P::mul(c, &q, &P::mul(c, &hn, &hs)?)?,
    ))
}
