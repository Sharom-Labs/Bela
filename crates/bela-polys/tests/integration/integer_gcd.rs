use num_bigint::BigInt;
use bela_polys::densearith::{dup_mul, dup_mul_ground};
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools::dup_inner_gcd;

#[test]
fn nonmonic_integer_gcd_with_content_and_unlucky_prime() {
    let k = &Dom::ZZ;
    let z = |n: i64| Coef::Int(BigInt::from(n));
    // Both inputs are dense enough for modular GCD. The cofactors differ
    // by a nonzero constant, hence are coprime over Q even when the first
    // prime makes them equal. The signed contents have gcd six.
    for offset in [1, 2_147_483_647] {
        let mut h: Vec<_> = (0..=64).map(|i| z(i % 7 - 3)).collect();
        h[0] = z(5);
        h[20] = Coef::Int(BigInt::from(1) << 140);
        let a = vec![z(1), z(-2), z(3)];
        let b = vec![z(1), z(-2), z(3 + offset)];
        let f = dup_mul_ground(&dup_mul(&h, &a, k), &z(-42), k);
        let g = dup_mul_ground(&dup_mul(&h, &b, k), &z(30), k);
        assert_eq!(
            dup_inner_gcd(&f, &g, k).unwrap(),
            (
                dup_mul_ground(&h, &z(6), k),
                dup_mul_ground(&a, &z(-7), k),
                dup_mul_ground(&b, &z(5), k),
            )
        );
    }
}

#[test]
fn dense_wide_coprime_integer_gcd_finishes_promptly() {
    use std::time::{Duration, Instant};

    let k = &Dom::ZZ;
    let mut seed = 29u64;
    let mut poly = |prime: u64| {
        let mut coeffs = vec![k.one()];
        for _ in 1..320 {
            let mut n = BigInt::from(0);
            for _ in 0..32 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                n = (n << 64) + seed;
            }
            coeffs.push(Coef::Int(n * prime));
        }
        coeffs.push(Coef::Int(prime.into()));
        coeffs
    };
    // Each monic input is Eisenstein at its own prime. The two inputs
    // differ at the constant coefficient, so they are coprime.
    let (f, g) = (poly(2), poly(3));
    let start = Instant::now();
    assert_eq!(dup_inner_gcd(&f, &g, k).unwrap(), (vec![k.one()], f, g));
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(100),
        "dense gcd took {elapsed:?}"
    );
}
