//! Nonlinear monomials: `integrate_hypertangent_polynomial` and
//! `integrate_nonlinear_no_specials`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

use super::RResult;
use super::basics::subs_seq;
use super::extension::DiffExt;
use super::hermite::{hermite_reduce, polynomial_reduce};
use super::poly as P;
use super::primitive::reduced_part;
use super::residue::{residue_reduce, residue_reduce_to_basic};

/// `integrate_hypertangent_polynomial(p, DE)`: `(q, c)`.
pub fn integrate_hypertangent_polynomial(
    c: &Context,
    p: &Poly,
    de: &mut DiffExt,
) -> RResult<(Poly, Poly)> {
    let t = de.t.clone();
    let (q, r) = polynomial_reduce(c, p, de)?;
    let tan = P::poly1(c, &c.add_(vec![c.pow_(&t, &c.int(2)), c.one()]), &t)?;
    let a = P::exquo(c, &de.d, &tan)?;
    let e = c.div_(&P::nth1(c, &r, 1), &c.mul_(vec![c.int(2), P::ex(c, &a)]));
    Ok((q, P::poly1(c, &e, &t)?))
}

/// `integrate_nonlinear_no_specials(a, d, DE, z)`: `(g, b)`.
pub fn integrate_nonlinear_no_specials(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
) -> RResult<(Expr, bool)> {
    let z = crate::given_or_dummy(c, z, "z")?;
    let s = de.backsub_pairs(c)?;
    let (g1, h, r) = hermite_reduce(c, a, d, de)?;
    let (g2, b) = residue_reduce(c, &h.0, &h.1, de, Some(&z), true)?;
    let g1e = c.div_(&P::ex(c, &g1.0), &P::ex(c, &g1.1));
    if !b {
        let g = c.add_(vec![
            subs_seq(c, &g1e, &s)?,
            residue_reduce_to_basic(c, &g2, de, &z)?,
        ]);
        return Ok((g, b));
    }
    let t = de.t.clone();
    let p = reduced_part(c, &h, &r, &g2, de, &z)?;
    let p = P::as_poly(c, &p, std::slice::from_ref(&t))?.ok_or_else(|| {
        crate::error::Error::Attribute("'NoneType' object has no attribute 'degree'".into())
    })?;
    let (q1, q2) = polynomial_reduce(c, &p, de)?;
    let b = !P::has_any(c, &q2, std::slice::from_ref(&t));
    let ret = c.add_(vec![
        subs_seq(c, &c.cancel(&c.add_(vec![g1e, P::ex(c, &q1)]), &[])?, &s)?,
        residue_reduce_to_basic(c, &g2, de, &z)?,
    ]);
    Ok((ret, b))
}
