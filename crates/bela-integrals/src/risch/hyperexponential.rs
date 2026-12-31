//! Integration in a hyperexponential monomial (`Dt/t` in `k`):
//! `integrate_hyperexponential_polynomial` and
//! `integrate_hyperexponential`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Compound, Context, Expr, Node, Special};
use bela_polytools::poly::Poly;

use super::basics::{as_poly_1t, derivation, frac_in, frac_in_pair, subs_seq};
use super::extension::DiffExt;
use super::hermite::hermite_reduce;
use super::nonelementary::non_elementary_integral;
use super::poly as P;
use super::primitive::{reduced_part, remainder};
use super::residue::{residue_reduce, residue_reduce_to_basic};
use super::{RResult, RischError};
use crate::Conds;
use crate::rde::risch_de;

/// `integrate_hyperexponential_polynomial(p, DE, z)`: `(qa, qd, b)` with
/// `p - D(qa/qd)` in `k` if `b`.
pub fn integrate_hyperexponential_polynomial(
    c: &Context,
    p: &Poly,
    de: &mut DiffExt,
    z: &Expr,
) -> RResult<(Poly, Poly, bool)> {
    let t1 = de.t.clone();
    let dtt = P::exquo(c, &de.d, &P::poly1(c, &t1, &t1)?)?;
    let mut qa = P::poly_int(c, 0, &t1)?;
    let mut qd = P::poly_int(c, 1, &t1)?;
    let mut b = true;
    if P::is_zero(c, p) {
        return Ok((qa, qd, b));
    }
    let lo = -P::deg_in(p, z)?;
    let hi = P::deg_in(p, &t1)?;
    let zs = std::slice::from_ref(z);
    let t1s = std::slice::from_ref(&t1);
    let pz = P::repoly(c, p, zs)?;
    let pt = P::repoly(c, p, t1s)?;
    de.with_decrement(|de| -> RResult<()> {
        let lt = de.t.clone();
        for i in lo..=hi {
            if i == 0 {
                continue;
            }
            let a = if i < 0 {
                P::nth1(c, &pz, -i)
            } else {
                P::nth1(c, &pt, i)
            };
            let (aa, ad) = frac_in(c, &a, &lt, false, true)?;
            let (aa, ad) = P::cancel(c, &aa, &ad)?;
            let idt = P::mul(c, &P::poly_int(c, i, &t1)?, &dtt)?;
            let (ia, id) = frac_in(c, &P::ex(c, &idt), &lt, false, true)?;
            match risch_de(c, &ia, &id, &aa, &ad, de) {
                Ok((va, vd)) => {
                    let (va, vd) = frac_in_pair(c, &va, &vd, &t1, true)?;
                    // Keep reciprocal powers polynomial in z = 1/t, not a
                    // fake Laurent generator inferred from a negative power.
                    let ti = if i > 0 {
                        P::poly1(c, &c.pow_(&t1, &c.int(i)), &t1)?
                    } else {
                        P::poly1(c, &c.pow_(z, &c.int(-i)), z)?
                    };
                    qa = P::add(
                        c,
                        &P::mul(c, &qa, &vd)?,
                        &P::mul(c, &P::mul(c, &va, &ti)?, &qd)?,
                    )?;
                    qd = P::mul(c, &qd, &vd)?;
                }
                Err(RischError::NonElementary) => b = false,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })?;
    Ok((qa, qd, b))
}

/// bela correction (not in SymPy 1.14): the value of the monomial `t` in
/// the degenerate case `Dt = 0` that `integrate_hyperexponential`'s
/// Piecewise splits off. SymPy takes `t = 1`, right only when `t`'s
/// exponent itself vanishes there: for `x*exp(a + b*x)` its `b = 0` piece
/// was `x**2/2`, not `exp(a)*x**2/2` (docs/known-differences-index.md, "The degenerate
/// piece of a Risch antiderivative drops a constant factor"). With `T(x)`
/// the function `t` stands for and `T'/T = k` free of `x` (the piece exists
/// only then), `Dt = 0` means `k = 0`, so `T` is constant and equals
/// `T(0)` (`sqrt(exp(a))` for `sqrt(exp(a + b*x))`, not `exp(a/2)`, which
/// differs from it for complex `a`). When
/// `T'/T` depends on `x` or `T(0)` is not finite, SymPy's 1 is kept.
fn degenerate_value(c: &Context, de: &DiffExt, s: &[(Expr, Expr)]) -> RResult<Expr> {
    let x = &de.x;
    // The function as the final result writes it (`risch_integrate`
    // applies `DE.backsubs` last).
    let backsubs = de.backsubs.clone().unwrap_or_default();
    let back = subs_seq(c, &subs_seq(c, &de.t, s)?, &backsubs)?;
    let ratio = c.cancel(&c.div_(&super::basics::diff(c, &back, x)?, &back), &[])?;
    if c.free_symbols(&ratio).contains(x) {
        return Ok(c.one());
    }
    let t0 = c.subs(&back, x, &c.zero())?;
    let nonfinite = crate::traverse::post_order(std::slice::from_ref(&t0))
        .iter()
        .any(|n| {
            matches!(
                n.node(),
                crate::expr::Node::Special(
                    Special::NaN
                        | Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                )
            )
        });
    if nonfinite || t0.is_zero() || c.free_symbols(&t0).contains(x) {
        return Ok(c.one());
    }
    Ok(t0)
}

/// `integrate_hyperexponential(a, d, DE, z, conds)`: `(g, i, b)`.
pub fn integrate_hyperexponential(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
    conds: Conds,
) -> RResult<(Expr, Expr, bool)> {
    let z = crate::given_or_dummy(c, z, "z")?;
    let mut s = vec![(z.clone(), c.pow_(&de.t, &c.int(-1)))];
    s.extend(de.backsub_pairs(c)?);
    let (g1, h, r) = hermite_reduce(c, a, d, de)?;
    let (g2, b) = residue_reduce(c, &h.0, &h.1, de, Some(&z), true)?;
    let g1e = c.div_(&P::ex(c, &g1.0), &P::ex(c, &g1.1));
    if !b {
        let i = remainder(c, a, d, &g1, &g2, de, &z)?;
        let i = c.cancel(&subs_seq(c, &i, &s)?, &[])?;
        let i = non_elementary_integral(c, &i, &de.x)?;
        let g = c.add_(vec![
            subs_seq(c, &g1e, &s)?,
            residue_reduce_to_basic(c, &g2, de, &z)?,
        ]);
        return Ok((g, i, b));
    }
    let p = reduced_part(c, &h, &r, &g2, de, &z)?;
    let t = de.t.clone();
    let pp = as_poly_1t(c, &p, &t, &z)?;
    let (qa, qd, b) = integrate_hyperexponential_polynomial(c, &pp, de, &z)?;
    let i = P::nth(c, &pp, &[0, 0]);
    let mut ret = c.add_(vec![
        subs_seq(c, &g1e, &s)?,
        residue_reduce_to_basic(c, &g2, de, &z)?,
    ]);
    let qas = subs_seq(c, &P::ex(c, &qa), &s)?;
    let qds = subs_seq(c, &P::ex(c, &qd), &s)?;
    let x = de.x.clone();
    // The other case has no answer to add where the condition is known to hold.
    let ne = c.relational(Compound::Unequality, &qds, &c.zero())?;
    let holds = matches!(ne.node(), Node::Special(Special::True));
    if conds == Conds::Piecewise && !c.free_symbols(&qds).contains(&x) && !holds {
        let rest = c.add_(vec![p.clone(), c.neg_(&i)]);
        // SymPy substitutes `t = 1` here; bela substitutes the value `t`
        // takes where its derivative vanishes (degenerate_value).
        let t0 = degenerate_value(c, de, &s)?;
        let rest = subs_seq(c, &c.subs(&rest, &t, &t0)?, &s)?;
        let hints = crate::IntegralHints {
            deep: false,
            ..Default::default()
        };
        let integral = c.integral_indef(&rest, &x)?;
        let integral = if crate::is_integral(&integral) {
            c.integral_doit(&integral, &hints)?
        } else {
            integral
        };
        let pw = c.piecewise(
            vec![
                (c.div_(&qas, &qds), ne),
                (integral, c.special(Special::True)),
            ],
            true,
        );
        ret = c.add_(vec![ret, pw]);
    } else {
        ret = c.add_(vec![ret, c.div_(&qas, &qds)]);
    }
    let i = if !b {
        let dq = P::sub(
            c,
            &P::mul(c, &qd, &derivation(c, &qa, de, false)?)?,
            &P::mul(c, &qa, &derivation(c, &qd, de, false)?)?,
        )?;
        let i = c.add_(vec![
            p.clone(),
            c.neg_(&c.div_(&P::ex(c, &dq), &P::ex(c, &P::pow(c, &qd, 2)))),
        ]);
        non_elementary_integral(c, &subs_seq(c, &c.cancel(&i, &[])?, &s)?, &x)?
    } else {
        i
    };
    Ok((ret, i, b))
}
