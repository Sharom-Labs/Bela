//! The Lazard-Rioboo-Rothstein-Trager resultant reduction:
//! `residue_reduce`, and its result as an expression
//! (`residue_reduce_to_basic`) and differentiated
//! (`residue_reduce_derivation`).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr, Func};
use bela_polytools::poly::Poly;

use super::basics::{derivation, subs_seq};
use super::extension::DiffExt;
use super::poly as P;
use super::rootsum::root_sum;
use super::split::splitfactor_sqf;

/// The `(s_i, S_i)` of the log part: `sum(RootSum(s_i, z*log(S_i)))`.
pub type LogPart = Vec<(Poly, Poly)>;

/// `gcd(f, g, *gens)` of polys.
pub(crate) fn gcd_gens(c: &Context, f: &Poly, g: &Poly, gens: &[Expr]) -> Result<Poly> {
    let f = P::repoly(c, f, gens)?;
    let g = P::repoly(c, g, gens)?;
    P::gcd(c, &f, &g)
}

/// The part of the logarithms of the simple `a/d` (`d` monic) whose residues
/// are in the constants of the tower, and the rest of `a/d`.
///
/// bela: SymPy finds every residue as a root of a resultant over the fractions
/// in the lower monomials, which grows fast with their number. For an
/// irreducible factor `q` of `d` the residue at its roots is `a/Dd` modulo `q`
/// (Bronstein, "Symbolic Integration I", 2nd ed., section 5.6), so that a
/// constant one is a quotient of two coefficients. The resultant is left with
/// the factors whose residues are not constant, or conjugate.
fn constant_residues(
    c: &Context,
    a: Poly,
    d: Poly,
    de: &mut DiffExt,
    z: &Expr,
) -> Result<(LogPart, Poly, Poly)> {
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let (numerator, _) = c.as_numer_denom(&P::ex(c, &d));
    let Ok((_, factors)) = c.factor_list(&numerator, &[]) else {
        return Ok((vec![], a, d));
    };
    let dd = derivation(c, &d, de, false)?;
    let mut groups: Vec<(Expr, Poly)> = vec![];
    let mut rest = P::poly_field(c, &c.one(), ts)?;
    for (q, k) in factors {
        if !crate::has(&q, &t) {
            continue;
        }
        if !k.expr(c).is_one() {
            return Ok((vec![], a, d));
        }
        let q = P::monic(c, &P::poly_field(c, &q, ts)?)?;
        let (ra, rd) = (P::rem(c, &a, &q)?, P::rem(c, &dd, &q)?);
        let mut residue = None;
        if !P::is_zero(c, &rd) && P::deg(&ra) == P::deg(&rd) {
            let r = c.cancel(&c.div_(&P::lc(c, &ra), &P::lc(c, &rd)), &[])?;
            if !de.t_list.iter().any(|t| crate::has(&r, t))
                && P::is_zero(
                    c,
                    &P::sub(c, &ra, &P::mul(c, &rd, &P::poly_field(c, &r, ts)?)?)?,
                )
            {
                residue = Some(r);
            }
        }
        let Some(residue) = residue else {
            rest = P::mul(c, &rest, &q)?;
            continue;
        };
        match groups.iter_mut().find(|(r, _)| *r == residue) {
            Some((_, p)) => *p = P::mul(c, p, &q)?,
            None => groups.push((residue, q)),
        }
    }
    if groups.is_empty() {
        return Ok((vec![], a, d));
    }
    // `a/d` is the sum of `a_i/d_i` over the groups, and the numerator of the
    // rest is `a*(d/rest)**-1` modulo it.
    let known = groups
        .iter()
        .map(|(r, p)| Ok((P::poly1(c, &c.sub_(z, r), z)?, p.clone())))
        .collect::<Result<LogPart>>()?;
    if P::deg(&rest) == 0 {
        return Ok((known, P::poly_int(c, 0, &t)?, rest));
    }
    let others = P::quo(c, &d, &rest)?;
    let inverse = c.poly_invert(&P::rem(c, &others, &rest)?, &rest)?;
    let a = P::rem(c, &P::mul(c, &a, &inverse)?, &rest)?;
    Ok((known, a, rest))
}

/// `residue_reduce(a, d, DE, z, invert)`: `(G, b)`, with `a/d - Dg` in
/// `k[t]` when `b` (`g` the sum of the `RootSum`s of `G`).
pub fn residue_reduce(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
    invert: bool,
) -> Result<(LogPart, bool)> {
    reduced(c, a, d, de, z, invert, false)
}

/// The same for an integral, with [`constant_residues`] first. Its polynomials
/// are other ones for the same sum.
pub(crate) fn residues(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: &Expr,
) -> Result<(LogPart, bool)> {
    reduced(c, a, d, de, Some(z), true, true)
}

fn reduced(
    c: &Context,
    a: &Poly,
    d: &Poly,
    de: &mut DiffExt,
    z: Option<&Expr>,
    invert: bool,
    constant_first: bool,
) -> Result<(LogPart, bool)> {
    let z = crate::given_or_dummy(c, z, "z")?;
    let zs = std::slice::from_ref(&z);
    let t = de.t.clone();
    let ts = std::slice::from_ref(&t);
    let (a, d) = P::cancel(c, a, d)?;
    let inv_lc = c.div_(&c.one(), &P::lc(c, &d));
    let a = P::ground(c, &P::to_field(c, &a)?, "mul", &inv_lc)?;
    let d = P::ground(c, &P::to_field(c, &d)?, "mul", &inv_lc)?;
    let below = de.t_below();
    let mut kkinv: Vec<Expr> = below.iter().map(|x| c.div_(&c.one(), x)).collect();
    kkinv.extend(below);
    if P::is_zero(c, &a) {
        return Ok((vec![], true));
    }
    let (_, a) = P::div(c, &a, &d)?;
    let (known, a, d) = if constant_first {
        constant_residues(c, a, d, de, &z)?
    } else {
        (vec![], a, d)
    };
    if P::is_zero(c, &a) {
        return Ok((known, true));
    }
    let pz = P::poly1(c, &z, &t)?;
    let dd = derivation(c, &d, de, false)?;
    let q = P::sub(c, &a, &P::mul(c, &pz, &dd)?)?;
    let (r, rr) = if P::deg_in(&dd, &t)? <= P::deg_in(&d, &t)? {
        P::resultant_prs(c, &d, &q)?
    } else {
        P::resultant_prs(c, &q, &d)?
    };
    let mut r_map: Vec<(i64, Poly)> = vec![];
    for i in rr {
        let k = P::deg(&i);
        if let Some(slot) = r_map.iter_mut().find(|(j, _)| *j == k) {
            slot.1 = i;
        } else {
            r_map.push((k, i));
        }
    }
    let r = P::poly(c, &r, zs)?;
    let (np, sp) = splitfactor_sqf(c, &r, de, true, Some(&z), false)?;
    let mut h_out = known;
    for (s, i) in sp {
        if i as i64 == P::deg_in(&d, &t)? {
            let s = P::monic(c, &P::repoly(c, &s, zs)?)?;
            h_out.push((s, d.clone()));
            continue;
        }
        let Some(mut h) = r_map
            .iter()
            .find(|(j, _)| *j == i as i64)
            .map(|(_, h)| h.clone())
        else {
            continue;
        };
        let h_lc = P::poly_field(c, &P::lc(c, &P::repoly(c, &h, ts)?), ts)?;
        let h_lc_sqf = P::sqf_list_include_all(c, &h_lc)?;
        for (a, j) in &h_lc_sqf {
            let g = gcd_gens(c, a, &P::pow(c, &s, *j), &kkinv)?;
            h = P::exquo(c, &P::repoly_field(c, &h, ts)?, &P::repoly(c, &g, ts)?)?;
        }
        let s = P::monic(c, &P::repoly(c, &s, zs)?)?;
        if invert {
            let h_lc = P::poly_field(c, &P::lc(c, &P::repoly(c, &h, ts)?), ts)?;
            let inv = c.poly_invert(&P::repoly_field(c, &h_lc, zs)?, &s)?;
            let mut coeffs = vec![c.one()];
            for coeff in P::coeffs(c, &h).into_iter().skip(1) {
                let cp = P::poly(c, &coeff, &inv.gens)?;
                let l = P::rem(c, &P::mul(c, &inv, &cp)?, &s)?;
                coeffs.push(P::ex(c, &l));
            }
            let monoms: Vec<Vec<usize>> = P::terms(c, &h).into_iter().map(|(m, _)| m).collect();
            let ts2: Vec<(Vec<usize>, Expr)> = monoms.into_iter().zip(coeffs).collect();
            h = P::from_terms(c, &ts2, ts)?;
        }
        h_out.push((s, h));
    }
    let mut tz = vec![t.clone(), z.clone()];
    tz.dedup();
    let mut b = true;
    for (i, _) in &np {
        let e = c.cancel(&P::ex(c, i), &[])?;
        if tz.iter().any(|v| crate::has(&e, v)) {
            b = false;
            break;
        }
    }
    Ok((h_out, b))
}

/// `residue_reduce_to_basic(H, DE, z)`.
pub fn residue_reduce_to_basic(c: &Context, h: &LogPart, de: &DiffExt, z: &Expr) -> Result<Expr> {
    let i = c.dummy(Some("i"), &[], None)?;
    let s = de.backsub_pairs(c)?;
    let mut acc = c.zero();
    for (a0, a1) in h {
        let log = c.func_(Func::Log, vec![P::ex(c, a1)]);
        let body = c.subs(&log, z, &i)?;
        let body = subs_seq(c, &body, &s)?;
        let body = c.mul_(vec![i.clone(), body]);
        let p = P::repoly(c, a0, std::slice::from_ref(z))?;
        acc = c.add_(vec![acc, root_sum(c, &p, &i, &body, false)?]);
    }
    Ok(acc)
}

/// `residue_reduce_derivation(H, DE, z)`.
pub fn residue_reduce_derivation(
    c: &Context,
    h: &LogPart,
    de: &mut DiffExt,
    z: &Expr,
) -> Result<Expr> {
    let i = c.dummy(Some("i"), &[], None)?;
    let mut acc = c.zero();
    for (a0, a1) in h {
        let da = P::ex(c, &derivation(c, a1, de, false)?);
        let num = c.subs(&da, z, &i)?;
        let den = c.subs(&P::ex(c, a1), z, &i)?;
        let body = c.mul_(vec![i.clone(), c.div_(&num, &den)]);
        let p = P::repoly(c, a0, std::slice::from_ref(z))?;
        acc = c.add_(vec![acc, root_sum(c, &p, &i, &body, false)?]);
    }
    Ok(acc)
}
