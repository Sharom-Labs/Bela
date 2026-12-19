use super::*;
use crate::densebasic::{dmp_from_dict, dmp_ground};
use crate::ff::FFDom;
use crate::rings::{Gen, NamedGen, PolyRing, SPoly};
use std::sync::Arc;

// Original full-product pseudo-remainders, independent of tail cancellation.
fn reference_dup(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    let (df, dg) = (dup_degree(f), dup_degree(g));
    let (mut r, mut dr) = (f.to_vec(), df);
    if g.is_empty() {
        return Err(PolyError::ZeroDivision);
    }
    if df < dg {
        return Ok(r);
    }
    let mut n = df - dg + 1;
    let lc_g = dup_lc(g, k);
    loop {
        let lc_r = dup_lc(&r, k);
        let shift = (dr - dg) as usize;
        n -= 1;
        let rr = dup_mul_ground(&r, &lc_g, k);
        let gg = dup_mul_term(g, &lc_r, shift, k);
        r = dup_sub(&rr, &gg, k);
        let previous = dr;
        dr = dup_degree(&r);
        if dr < dg {
            break;
        } else if dr >= previous {
            return Err(division_failed());
        }
    }
    Ok(dup_mul_ground(&r, &k.pow(&lc_g, n as usize), k))
}

fn reference(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(reference_dup(f.leaf(), g.leaf(), k)?));
    }
    let (df, dg) = (dmp_degree(f, u), dmp_degree(g, u));
    if dg < 0 {
        return Err(PolyError::ZeroDivision);
    }
    let (mut r, mut dr) = (f.clone(), df);
    if df < dg {
        return Ok(r);
    }
    let mut n = df - dg + 1;
    let lc_g = dmp_lc(g, u);
    loop {
        let lc_r = dmp_lc(&r, u);
        let shift = (dr - dg) as usize;
        n -= 1;
        let rr = dmp_mul_term(&r, &lc_g, 0, u, k);
        let gg = dmp_mul_term(g, &lc_r, shift, u, k);
        r = dmp_sub(&rr, &gg, u, k);
        let previous = dr;
        dr = dmp_degree(&r, u);
        if dr < dg {
            break;
        } else if dr >= previous {
            return Err(division_failed());
        }
    }
    let c = dmp_pow(&lc_g, n as usize, u - 1, k);
    Ok(dmp_mul_term(&r, &c, 0, u, k))
}

#[test]
fn exact_pseudo_remainder_matches_full_leading_products() {
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("t".into())))], Dom::ZZ);
    let domains = [
        Dom::ZZ,
        Dom::QQ,
        Dom::FF(Arc::new(FFDom::new(17.into(), true))),
        Dom::FF(Arc::new(FFDom::new(4.into(), true))),
        Dom::Poly(ring),
        Dom::RR(53),
    ];
    for k in domains {
        for u in 0..=2 {
            for seed in 1..=4 {
                let polynomial = |degree: usize| {
                    let terms = (0..8)
                        .map(|i| {
                            let mut monomial = vec![0; u + 1];
                            monomial[0] = i % (degree + 1);
                            for (j, exponent) in monomial.iter_mut().enumerate().skip(1) {
                                *exponent = (i + j + seed) % 3;
                            }
                            let n = ((i + 1) * seed) as i64 % 7 - 3;
                            let c = if let Dom::Poly(ring) = &k {
                                let t = SPoly::generator(ring, 0);
                                Coef::Poly(Arc::new(
                                    t.mul_ground(&Coef::int(n)).add(&SPoly::one(ring)),
                                ))
                            } else {
                                k.from_int(n)
                            };
                            (monomial, c)
                        })
                        .collect::<Vec<_>>();
                    dmp_from_dict(&terms, u, &k)
                };
                for f in [polynomial(4), dmp_zero(u)] {
                    for g in [
                        polynomial(2),
                        dmp_one(u, &k),
                        dmp_ground(&k.from_int(3), u),
                        dmp_zero(u),
                    ] {
                        assert_eq!(dmp_prem(&f, &g, u, &k), reference(&f, &g, u, &k));
                    }
                }
            }
        }
    }
}

#[test]
fn inexact_coefficient_towers_do_not_cancel_leading_arithmetic() {
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("t".into())))], Dom::RR(53));
    assert!(!prem_cancels_leading(&Dom::RR(53)));
    assert!(!prem_cancels_leading(&Dom::CC(53)));
    assert!(!prem_cancels_leading(&Dom::Poly(ring.clone())));
    assert!(!prem_cancels_leading(&Dom::Frac(ring)));
}
