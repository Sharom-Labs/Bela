use super::*;
use crate::ff::FFDom;
use std::sync::Arc;

#[test]
fn coefficient_domain_conversion_strips_before_galois_algorithms() {
    let k = Dom::FF(Arc::new(FFDom::new(11.into(), true)));
    for f in [vec![0, 0, 0], vec![0, 0, 1]] {
        let f: Vec<_> = f.into_iter().map(|n| k.from_int(n)).collect();
        assert_eq!(dup_gf_sqf_part(&f, &k).unwrap(), vec![k.one()]);
    }
    let zero = vec![k.zero(); 3];
    assert_eq!(dup_gf_factor(&zero, &k).unwrap(), (k.zero(), vec![]));
}

#[test]
fn factors_over_a_prime_above_u64() {
    use crate::densearith::dup_mul;
    let p = BigInt::from(18_446_744_073_709_551_629u128);
    let k = Dom::FF(Arc::new(FFDom::new(p, true)));
    let poly = |cs: &[i64]| cs.iter().map(|&c| k.from_int(c)).collect::<Vec<_>>();
    // A repeated degree-two block and two distinct degree-one factors.
    // 2 is a nonsquare since the prime is 5 mod 8.
    let (a, b, c) = (poly(&[1, -2]), poly(&[1, 2]), poly(&[1, 0, -2]));
    let f = poly(&[7, 0, -56, 0, 140, 0, -112]);
    let (lc, factors) = dup_gf_factor(&f, &k).unwrap();
    assert_eq!(lc, k.from_int(7));
    assert_eq!(factors, vec![(b, 1), (a, 1), (c, 2)]);
    let mut reconstructed = vec![lc];
    for (factor, m) in factors {
        for _ in 0..m {
            reconstructed = dup_mul(&reconstructed, &factor, &k);
        }
    }
    assert_eq!(reconstructed, f);
}
