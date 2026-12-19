//! The maximal order of a number field by the Round Two algorithm
//! (`sympy/polys/numberfields/basis.py`).

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::homs::{endomorphism_vector, hom_kernel, hom_matrix};
use super::modules::{ModElt, Module};
use super::utilities::extract_fundamental_discriminant;
use super::{NFError, NFResult};
use crate::domain::{Coef, Dom};
use crate::galoistools as gt;

type Z = BigInt;
type Q = BigRational;

fn small(p: &Z) -> NFResult<u64> {
    p.to_u64()
        .ok_or_else(|| NFError::NotImplemented("prime too large".into()))
}

/// Rejects a residue characteristic `p` that is not a prime, with the error
/// SymPy raises where it rejects one: `ValueError` for a negative modulus,
/// `NotInvertible` ("zero divisor") for a composite. SymPy loops forever on
/// `p = 0` or `+-1` in `nilradical_mod_p`, and for some composites returns
/// meaningless modules or "prime" ideals instead of raising.
pub fn check_residue_characteristic(p: &Z) -> NFResult<()> {
    if p.is_negative() {
        return Err(NFError::Value(format!(
            "modulus must be a positive integer, got {p}"
        )));
    }
    if *p < Z::from(2) {
        return Err(NFError::Value(format!("p = {p} is not a prime")));
    }
    if !bela_ntheory::isprime(p) {
        return Err(NFError::Poly(crate::domain::PolyError::NotInvertible));
    }
    Ok(())
}

/// A polynomial over `ZZ` reduced modulo `p`.
pub fn gf_of(f: &[Z], p: u64) -> gt::Gf {
    let fz: Vec<Coef> = f.iter().map(|c| Coef::Int(c.clone())).collect();
    gt::gf_from_int_poly(&fz, p)
}

/// A polynomial over `GF(p)` lifted to `ZZ` with symmetric coefficients
/// (`Poly(f_bar, domain=ZZ)`).
pub fn gf_lift(f: &[u64], p: u64) -> Vec<Z> {
    gt::gf_to_int_poly(f, p, true)
        .into_iter()
        .map(|c| c.as_int().clone())
        .collect()
}

/// `T.make_monic_over_integers_by_scaling_roots()` for `T` over `QQ`.
pub fn monic_over_integers(t: &[Q]) -> NFResult<(Vec<Z>, Z)> {
    if t.first().is_some_and(|c| *c == Q::one()) && t.iter().all(|c| c.is_integer()) {
        return Ok((t.iter().map(|c| c.to_integer()).collect(), Z::one()));
    }
    let q = Dom::QQ;
    let f: Vec<Coef> = t.iter().map(|c| Coef::Rat(c.clone())).collect();
    let fm = crate::densetools::dup_monic(&f, &q)?;
    let (c, _) = crate::densetools::dup_clear_denoms(&fm, &q, None, false);
    let cq = q.convert_from(&c, &Dom::ZZ)?;
    let g = crate::densetools::dup_transform(&fm, &[q.one(), q.zero()], &[cq], &q);
    Ok((
        g.iter()
            .map(|x| match x {
                Coef::Rat(r) => r.to_integer(),
                Coef::Int(n) => n.clone(),
                _ => unreachable!(),
            })
            .collect(),
        c.as_int().clone(),
    ))
}

/// `_apply_Dedekind_criterion(T, p)`: `(U_bar, m)`.
pub fn dedekind(t: &[Z], p: &Z) -> NFResult<(gt::Gf, usize)> {
    let pu = small(p)?;
    let tb = gf_of(t, pu);
    let (lc, fl) = gt::gf_factor(&tb, pu)?;
    if lc != 1 {
        return Err(NFError::Value("assertion failed: lc == 1".into()));
    }
    let mut g = vec![1u64];
    for (ti, _) in &fl {
        g = gt::gf_mul(&g, ti, pu);
    }
    let h = gt::gf_quo(&tb, &g, pu)?;
    let (gz, hz) = (gf_lift(&g, pu), gf_lift(&h, pu));
    let zz = Dom::ZZ;
    let c = |v: &[Z]| v.iter().map(|x| Coef::Int(x.clone())).collect::<Vec<_>>();
    let gh = crate::densearith::dup_mul(&c(&gz), &c(&hz), &zz);
    let diff = crate::densearith::dup_sub(&gh, &c(t), &zz);
    let f = crate::densearith::dup_quo_ground(&diff, &Coef::Int(p.clone()), &zz)?;
    let fb = gt::gf_from_int_poly(&f, pu);
    let mut zb = fb;
    for b in [&g, &h] {
        zb = gt::gf_gcd(&zb, b, pu)?;
    }
    let ub = gt::gf_quo(&tb, &zb, pu)?;
    let m = gt::gf_degree(&zb).max(0) as usize;
    Ok((ub, m))
}

/// `nilradical_mod_p(H, p, q)`.
pub fn nilradical_mod_p(h: &Arc<Module>, p: &Z, q: Option<&Z>) -> NFResult<Arc<Module>> {
    // SymPy loops forever for `|p| < 2` (no power of `p` reaches `n`).
    check_residue_characteristic(p)?;
    let n = h.n;
    let q = match q {
        Some(q) => q.clone(),
        None => {
            let mut q = p.clone();
            while q < Z::from(n) {
                q *= p;
            }
            q
        }
    };
    let qe = q
        .to_u64()
        .ok_or_else(|| NFError::NotImplemented("exponent".into()))?;
    let hh = h.clone();
    let m = hom_matrix(
        h,
        n,
        &mut |x: &ModElt| Module::represent(&hh, &x.pow(qe)?),
        Some(p),
    )?;
    hom_kernel(h, m, Some(p))
}

/// `_second_enlargement(H, p, q)`.
fn second_enlargement(h: &Arc<Module>, p: &Z, q: &Z) -> NFResult<(Arc<Module>, Arc<Module>)> {
    let ip = nilradical_mod_p(h, p, Some(q))?;
    let parent = h.parent().expect("a submodule").clone();
    let b =
        Module::submodule_from_matrix(&parent, h.matrix().matmul(ip.matrix())?, h.denom().clone())?;
    let ph = Module::mul_rational(h, &Q::from_integer(p.clone()));
    let c = Module::add(&b, &ph, true, None)?;
    let cn = c.n;
    let cc = c.clone();
    let m = hom_matrix(
        h,
        cn * cn,
        &mut |x: &ModElt| endomorphism_vector(&cc, x),
        Some(p),
    )?;
    let gamma = hom_kernel(h, m, Some(p))?;
    let g =
        Module::submodule_from_matrix(&parent, h.matrix().matmul(gamma.matrix())?, h.denom() * p)?;
    let h1 = Module::add(&g, h, true, None)?;
    Ok((h1, ip))
}

/// The result of `round_two(T)`: the maximal order (a submodule of the
/// power basis of `T` made monic over the integers), the discriminant, and
/// the last nilradical computed with its prime.
pub struct RoundTwo {
    pub zk: Arc<Module>,
    pub dk: Z,
    pub radical: Option<(Z, Arc<Module>)>,
}

/// `round_two(T)` for `T` over `QQ` (irreducible), on the power basis
/// `ztheta` of `T` made monic.
pub fn round_two(ztheta: &Arc<Module>, t: &[Z]) -> NFResult<RoundTwo> {
    let n = t.len() - 1;
    let zz = Dom::ZZ;
    let tc: Vec<Coef> = t.iter().map(|c| Coef::Int(c.clone())).collect();
    let d = crate::euclidtools::dup_discriminant(&tc, &zz)?
        .as_int()
        .clone();
    let (_, mut f) = extract_fundamental_discriminant(&d)?;
    let mut h = Module::whole_submodule(ztheta);
    let mut nilrad: Option<Arc<Module>> = None;
    let mut last_p = Z::zero();
    while let Some((p, e)) = f.pop() {
        last_p = p.clone();
        let (ub, m) = dedekind(t, &p)?;
        if m == 0 {
            continue;
        }
        let pu = small(&p)?;
        let uq: Vec<Q> = gf_lift(&ub, pu).into_iter().map(Q::from_integer).collect();
        let u = Module::element_from_poly(ztheta, &uq)?;
        let up = u.mul_rational(&Q::new(Z::one(), p.clone()));
        let uh = Module::mul_element(&h, &up, true, None)?;
        let common_denom = h.denom().lcm(uh.denom());
        // The common-denominator lattice contains the scaled full-rank H
        // block. Its HNF determinant divides that block's determinant, not
        // necessarily the polynomial discriminant (#30726).
        let mut d_modulus = num_traits::pow(&common_denom / h.denom(), n);
        for i in 0..n {
            d_modulus *= h.matrix().a[i][i].as_int();
        }
        h = Module::add(&h, &uh, true, Some(&d_modulus))?;
        if (e as usize) <= m {
            continue;
        }
        let mut q = p.clone();
        while q < Z::from(n) {
            q *= &p;
        }
        let (mut h1, mut ip) = second_enlargement(&h, &p, &q)?;
        while !Module::same(&h1, &h) {
            h = h1;
            let r = second_enlargement(&h, &p, &q)?;
            h1 = r.0;
            ip = r.1;
        }
        nilrad = Some(ip);
    }
    let radical = nilrad.map(|r| (last_p, r));
    let zk = h;
    *zk.starts_with_unity.lock().unwrap() = Some(true);
    *zk.sq_maxrank_hnf.lock().unwrap() = Some(true);
    let det = zk.matrix().det()?.as_int().clone();
    let num = &d * &det * &det;
    let den = num_traits::pow(zk.denom().clone(), 2 * n);
    let dk = num.div_floor(&den);
    Ok(RoundTwo { zk, dk, radical })
}

#[cfg(test)]
#[path = "basis/tests.rs"]
mod tests;
