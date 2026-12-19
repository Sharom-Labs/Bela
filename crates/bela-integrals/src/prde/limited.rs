//! Limited integration: `f = Dv + Sum(ci*wi)`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolymatrixContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::Context;
use bela_polytools::poly::Poly;

use super::param::param_risch_de;
use crate::rde::order::order_at_oo;
use crate::risch::basics::derivation;
use crate::risch::poly as P;
use crate::risch::split::{Frac, splitfactor};
use crate::risch::{Case, DiffExt, RResult, not_impl};

/// `limited_integrate_reduce(fa, fd, G, DE)`: `(a, b, h, N, g, V)`.
#[allow(clippy::type_complexity)]
pub fn limited_integrate_reduce(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    g: &[Frac],
    de: &mut DiffExt,
) -> RResult<(Poly, Poly, Poly, i64, Frac, Vec<Frac>)> {
    let t = de.t.clone();
    let (dn, ds) = splitfactor(c, fd, de, false, None)?;
    let mut en = vec![];
    let mut es = vec![];
    for (_, gd) in g {
        let (n, s) = splitfactor(c, gd, de, false, None)?;
        en.push(n);
        es.push(s);
    }
    let mut cc = dn.clone();
    for e in &en {
        cc = P::lcm(c, &cc, e)?;
    }
    let hn = P::gcd(c, &cc, &P::diff_in(c, &cc, &t)?)?;
    if !matches!(
        de.case,
        Case::Base | Case::Primitive | Case::Exp | Case::Tan
    ) {
        return Err(not_impl(""));
    }
    let mut hs = ds.clone();
    for e in &es {
        hs = P::lcm(c, &hs, e)?;
    }
    let a = P::mul(c, &hn, &hs)?;
    let mut b = P::neg(c, &derivation(c, &hn, de, false)?);
    b = P::sub(
        c,
        &b,
        &P::quo(c, &P::mul(c, &hn, &derivation(c, &hs, de, false)?)?, &hs)?,
    )?;
    let mut mu = order_at_oo(c, fa, fd, &t)?;
    let mut mg = i64::MAX;
    for (ga, gd) in g {
        mg = mg.min(order_at_oo(c, ga, gd, &t)?);
    }
    mu = mu.min(mg);
    let n = P::deg_in(&hn, &t)? + P::deg_in(&hs, &t)? + 0.max(1 - P::deg_in(&de.d, &t)? - mu);
    let v = g
        .iter()
        .map(|(ga, gd)| P::cancel(c, &P::mul(c, &P::mul(c, &P::neg(c, &a), &hn)?, ga)?, gd))
        .collect::<crate::error::Result<Vec<_>>>()?;
    let gf = P::cancel(c, &P::mul(c, &P::mul(c, &a, &hn)?, fa)?, fd)?;
    Ok((a.clone(), b, a, n, gf, v))
}

/// `limited_integrate(fa, fd, G, DE)`: `((Ya, Yd), C)` or `None`.
pub fn limited_integrate(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    g: &[Frac],
    de: &mut DiffExt,
) -> RResult<Option<(Frac, Vec<Poly>)>> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let fa = P::mul(c, fa, &P::poly(c, &c.div_(&c.one(), &P::lc(c, fd)), ts)?)?;
    let fd = P::monic(c, fd)?;
    let fz = P::poly_int(c, 0, &t)?;
    let fo = P::poly_int(c, 1, &t)?;
    let mut gg = vec![(fa, fd)];
    gg.extend(g.iter().cloned());
    let guessed = de.guessed_bounds;
    let (h, a) = param_risch_de(c, &fz, &fo, &gg, de)?;
    let v: Vec<_> = c
        .pm_nullspace(&a)?
        .into_iter()
        .filter(|v| !P::is_zero(c, &v.data[0]))
        .collect();
    let Some(v0) = v.first() else {
        // bela: "no solution" proves non-elementarity only when every
        // degree bound behind it was proved.
        if de.guessed_bounds != guessed {
            return Err(not_impl(
                "limited_integrate(): no solution within a guessed degree bound; \
                 a complete bound needs the full parametric logarithmic derivative algorithm",
            ));
        }
        return Ok(None);
    };
    let c0 = P::ex(c, &v0.data[0]);
    let v = c.pm_div(v0, &c.neg_(&c0))?;
    let r = h.len();
    let m = v.data.len() - r - 1;
    let cs: Vec<Poly> = v.data[1..m + 1].to_vec();
    // `y = -sum(v[m + 1 + i]*h[i][0]/h[i][1] for i in range(r))`
    let mut acc = c.zero();
    for (i, (ha, hd)) in h.iter().enumerate() {
        let term = c.div_(
            &c.mul_(vec![P::ex(c, &v.data[m + 1 + i]), P::ex(c, ha)]),
            &P::ex(c, hd),
        );
        acc = c.add_(vec![acc, term]);
    }
    let y = c.neg_(&acc);
    let (yn, yd) = c.as_numer_denom(&y);
    let ya = P::poly(c, &yn, ts)?;
    let yd = P::poly(c, &yd, ts)?;
    let ya = P::mul(c, &ya, &P::poly(c, &c.div_(&c.one(), &P::lc(c, &yd)), ts)?)?;
    let yd = P::monic(c, &yd)?;
    // bela: check f == Dy + Sum(ci*wi) before anyone builds on it. A
    // wrong solution here leaves a wrong remainder, which the Risch
    // algorithm would then certify as non-elementary.
    let dy = P::sub(
        c,
        &P::mul(c, &yd, &derivation(c, &ya, de, false)?)?,
        &P::mul(c, &ya, &derivation(c, &yd, de, false)?)?,
    )?;
    let mut residual = vec![
        c.div_(&P::ex(c, &gg[0].0), &P::ex(c, &gg[0].1)),
        c.neg_(&c.div_(&P::ex(c, &dy), &P::ex(c, &P::pow(c, &yd, 2)))),
    ];
    for (ci, (wa, wd)) in cs.iter().zip(g) {
        residual.push(c.neg_(&c.div_(
            &c.mul_(vec![P::ex(c, ci), P::ex(c, wa)]),
            &P::ex(c, wd),
        )));
    }
    if !c.cancel(&c.add_(residual), &[])?.is_zero() {
        return Err(not_impl(
            "limited_integrate(): the computed solution does not satisfy the equation",
        ));
    }
    Ok(Some(((ya, yd), cs)))
}
