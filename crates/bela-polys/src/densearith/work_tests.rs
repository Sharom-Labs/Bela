use super::*;
use crate::ff::FFDom;
use crate::galoistools::{gf_add, gf_div, gf_mul, gf_sub};
use crate::rings::{Gen, PolyRing, SPoly};
use bela_par::work::limited;

fn used<T>(f: impl FnOnce() -> T) -> u64 {
    limited(1 << 40, f).1.unwrap()
}

#[test]
fn short_products_and_sums_count_as_work() {
    let k = Dom::ZZ;
    let f = |n: i64| (1..=n).map(|i| k.from_int(i)).collect::<Vec<_>>();
    assert!(used(|| dup_mul(&f(80), &f(80), &k)) >= 80 * 80 / 16);
    assert!(used(|| dup_sqr(&f(80), &k)) >= 80 * 80 / 16);
    assert!(used(|| dup_add(&f(80), &f(70), &k)) >= 80 / 16);
    assert!(used(|| dup_sub(&f(70), &f(80), &k)) >= 80 / 16);
    let (g, h): (Vec<u64>, Vec<u64>) = ((1..=80).collect(), (2..=41).collect());
    let p = 1_000_003;
    assert!(used(|| gf_mul(&g, &h, p)) >= 80 * 40 / 16);
    assert!(used(|| gf_div(&g, &h, p).unwrap()) >= 41 * 40 / 16);
    assert!(used(|| gf_add(&g, &h, p)) >= 80 / 16);
    assert!(used(|| gf_sub(&h, &g, p)) >= 80 / 16);
}

/// `x0**n + ... + x6**n + 1`, almost all of whose dense coefficients are zero.
fn sparse(k: &Dom, n: usize) -> SPoly {
    let gens = (0..7).map(|i| Gen::named(&format!("x{i}"))).collect();
    let ring = PolyRing::new(gens, k.clone());
    let power = |i| (0..7).map(|j| if i == j { n } else { 0 }).collect();
    let terms = (0..8).map(|i| (power(i), k.from_int(i as i64 + 1)));
    SPoly::from_terms(&ring, terms.collect::<Vec<_>>())
}

#[test]
fn a_product_of_mostly_zero_rows_ends_at_the_work_limit() {
    for k in [
        Dom::ZZ,
        Dom::ZZ_I,
        Dom::FF(FFDom::new(7.into(), true).into()),
    ] {
        let (f, g) = (sparse(&k, 5).to_dense(), sparse(&k, 4).to_dense());
        for product in [dmp_mul, |f: &Dmp, _: &Dmp, u, k: &Dom| dmp_sqr(f, u, k)] {
            assert!(limited(30, || product(&f, &g, 6, &k)).1.is_none());
        }
    }
}

/// A product that was cut short is no reason for a panic in what goes on with
/// it, and does not stay.
#[test]
fn a_gcd_may_end_at_any_work_limit() {
    for k in [Dom::ZZ, Dom::ZZ_I] {
        let gens = ["x", "y", "z"].map(Gen::named).to_vec();
        let ring = PolyRing::new(gens, k.clone());
        let poly = |terms: &[([usize; 3], i64)]| {
            let terms = terms.iter().map(|(m, n)| (m.to_vec(), k.from_int(*n)));
            SPoly::from_terms(&ring, terms.collect::<Vec<_>>())
        };
        let common = poly(&[([1, 1, 0], 2), ([0, 0, 1], 3), ([0, 0, 0], 1)]);
        let f = common.mul(&poly(&[([2, 0, 0], 1), ([0, 1, 1], -5), ([0, 0, 0], 2)]));
        let g = common.mul(&poly(&[([1, 0, 1], 4), ([0, 2, 0], 1), ([0, 0, 0], -1)]));
        let whole = f.cofactors(&g).unwrap();
        let mut limit = 1;
        while limited(limit, || f.cofactors(&g).is_ok()).1.is_none() {
            assert_eq!(f.cofactors(&g).unwrap(), whole);
            limit += 1 + limit / 6;
        }
    }
}
