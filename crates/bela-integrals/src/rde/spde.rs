//! Rothstein's special polynomial differential equation algorithm.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use crate::risch::basics::{derivation, gcdex_diophantine};
use crate::risch::poly as P;
use crate::risch::{DiffExt, RResult, RischError};

/// `spde(a, b, c, n, DE)`: `(B, C, m, alpha, beta)` such that the
/// solutions of `a*Dq + b*q == c` of degree at most `n` are
/// `q = alpha*h + beta` with `deg(h) <= m` and `Dh + B*h == C`.
pub fn spde(
    c: &Context,
    a: &Poly,
    b: &Poly,
    cc: &Poly,
    n: &Expr,
    de: &mut DiffExt,
) -> RResult<(Poly, Poly, Expr, Poly, Poly)> {
    let t = de.t.clone();
    let zero = P::poly_int(c, 0, &t)?;
    let mut alpha = P::poly_int(c, 1, &t)?;
    let mut beta = P::poly_int(c, 0, &t)?;
    let (mut a, mut b, mut cc, mut n) = (a.clone(), b.clone(), cc.clone(), n.clone());
    loop {
        if P::is_zero(c, &cc) {
            return Ok((zero.clone(), zero.clone(), c.zero(), zero, beta));
        }
        if c.is_lt(&n, &c.zero()) == Some(true) {
            return Err(RischError::NonElementary);
        }
        let g = P::gcd(c, &a, &b)?;
        if !P::is_zero(c, &P::rem(c, &cc, &g)?) {
            return Err(RischError::NonElementary);
        }
        a = P::quo(c, &a, &g)?;
        b = P::quo(c, &b, &g)?;
        cc = P::quo(c, &cc, &g)?;
        if P::deg_in(&a, &t)? == 0 {
            let b = P::quo(c, &P::to_field(c, &b)?, &a)?;
            let cc = P::quo(c, &P::to_field(c, &cc)?, &a)?;
            return Ok((b, cc, n, alpha, beta));
        }
        let (r, z) = gcdex_diophantine(c, &b, &a, &cc)?;
        b = P::add(c, &b, &derivation(c, &a, de, false)?)?;
        cc = P::sub(c, &z, &derivation(c, &r, de, false)?)?;
        n = c.add_(vec![n, c.int(-P::deg_in(&a, &t)?)]);
        beta = P::add(c, &beta, &P::mul(c, &alpha, &r)?)?;
        alpha = P::mul(c, &alpha, &a)?;
    }
}
