//! The norm over a quadratic field in closed form: for
//! `minpoly = c2*a**2 + c1*a + c0` and `f = A + a*B` with `B != 0`,
//!
//! ```text
//! res(minpoly, f) = c2*(A + a1*B)*(A + a2*B) = c2*A**2 - c1*A*B + c0*B**2,
//! ```
//!
//! and `A**2` when `B = 0` (`f` of degree 0 in `a`).

use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use crate::densearith::{dmp_add, dmp_mul, dmp_mul_ground, dmp_sqr, dmp_sub};
use crate::densebasic::{Dmp, dmp_zero_p};
use crate::domain::{Coef, Dom};

/// `res(minpoly, A + a*B)` with `parts = [A, B]` over `QQ`.
pub(super) fn norm(parts: &[Dmp], u: usize, modulus: &[BigRational]) -> Dmp {
    let q = Dom::QQ;
    let (a, b) = (&parts[0], &parts[1]);
    let a2 = dmp_sqr(a, u, &q);
    if dmp_zero_p(b, u) {
        return a2;
    }
    let scaled = |p: Dmp, c: &BigRational| {
        if c.is_one() {
            p
        } else {
            dmp_mul_ground(&p, &Coef::Rat(c.clone()), u, &q)
        }
    };
    let (c2, c1, c0) = (&modulus[0], &modulus[1], &modulus[2]);
    let mut r = scaled(a2, c2);
    if !c1.is_zero() {
        r = dmp_sub(&r, &scaled(dmp_mul(a, b, u, &q), c1), u, &q);
    }
    if !c0.is_zero() {
        r = dmp_add(&r, &scaled(dmp_sqr(b, u, &q), c0), u, &q);
    }
    r
}
