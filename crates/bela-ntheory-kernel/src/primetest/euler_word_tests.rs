use super::*;
fn reference(n: &BigInt, a: &BigInt) -> NResult<bool> {
    if *a < big(1) {
        return Err("a should be an integer greater than 0".into());
    }
    if *n < big(1) {
        return Err("n should be an integer greater than 0".into());
    }
    if n.is_one() {
        return Ok(false);
    }
    if a.is_one() {
        return Ok(*n == big(2) || n.is_odd());
    }
    if n.is_even() {
        return Ok(*n == big(2));
    }
    if !n.gcd(a).is_one() {
        return Err("The two numbers should be relatively prime".into());
    }
    let x = a.modpow(&((n - 1) >> 1), n);
    Ok(x.is_one() || x == n - 1)
}

#[test]
fn word_euler_matches_independent_bigint_reference_and_errors() {
    let mut values: Vec<BigInt> = (-3..130).map(big).collect();
    values.extend([
        BigInt::from((1_u64 << 63) - 1),
        BigInt::from((1_u64 << 63) + 1),
        BigInt::from(u64::MAX - 58),
        BigInt::from(u64::MAX),
        (BigInt::one() << 64) + 13,
        (BigInt::one() << 127) - 1,
    ]);
    for n in &values {
        for a in &values {
            let expected = reference(n, a);
            assert_eq!(is_euler_pseudoprime(n, a), expected, "n={n}, a={a}");
            if let (Some(n), Some(a)) = (n.to_u64(), a.to_u64()) {
                assert_eq!(is_euler_pseudoprime_u64(n, a), expected);
            }
        }
    }
}
