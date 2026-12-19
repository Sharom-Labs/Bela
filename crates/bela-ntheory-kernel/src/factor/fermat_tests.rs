//! #28624: a limited Fermat split is not a certified prime factorization.
use super::*;

#[derive(Default)]
struct PrimeOnlyCache {
    writes: Vec<(BigInt, BigInt)>,
}

impl Hooks for PrimeOnlyCache {
    fn cache_add(&mut self, _n: &BigInt, _factors: &[BigInt]) {
        panic!("an uncertified Fermat split must not call the prime-cache bulk API");
    }

    fn cache_set(&mut self, n: &BigInt, p: &BigInt) {
        assert!(isprime(p));
        assert!((n % p).is_zero());
        self.writes.push((n.clone(), p.clone()));
    }
}

fn limited() -> Opts {
    Opts {
        limit: Some(BigInt::from(1u32 << 15)),
        use_rho: false,
        use_pm1: false,
        ..Opts::default()
    }
}

fn product(factors: &Factors) -> BigInt {
    factors.0.iter().fold(BigInt::one(), |n, (p, e)| {
        n * p.pow(u32::try_from(*e).expect("small certificate exponents"))
    })
}

#[test]
fn limited_fermat_preserves_composite_residuals_without_caching_them() {
    let d = (BigInt::one() << 64usize) + BigInt::one();
    // Independent explicit certificate that this residual is NOT prime.
    assert_eq!(d, BigInt::from(274177u32) * BigInt::from(67280421310721u64));
    let n = &d * (&d + 2u32);
    let mut cache = PrimeOnlyCache::default();
    let factors = factorint_with(&n, &limited(), &mut cache);
    assert_eq!(factors.get(&d), Some(1));
    assert_eq!(factors.get(&(&d + 2u32)), Some(1));
    assert_eq!(product(&factors), n);
}

#[test]
fn original_upstream_fermat_regression_keeps_all_factors() {
    let n = BigInt::parse_bytes(b"978188756923448938700236182276357436", 10).unwrap();
    let a = BigInt::from(494517127261244783u64);
    let b = BigInt::from(494517127415229473u64);
    assert_eq!(BigInt::from(4u32) * &a * &b, n);
    let mut cache = PrimeOnlyCache::default();
    let factors = factorint_with(&n, &limited(), &mut cache);
    assert_eq!(factors.get(&BigInt::from(2u32)), Some(2));
    assert_eq!(factors.get(&a), Some(1));
    assert_eq!(factors.get(&b), Some(1));
    assert_eq!(product(&factors), n);
}

#[test]
fn independently_certified_prime_cache_writes_are_retained() {
    let n = BigInt::from(1000000007u64);
    let mut cache = PrimeOnlyCache::default();
    let factors = factorint_with(&n, &limited(), &mut cache);
    assert_eq!(product(&factors), n);
    assert!(cache.writes.contains(&(n.clone(), n)));
}
