use super::*;
use num_bigint::BigInt;

#[test]
fn integer_norm_matches_generic_absolute_sum_at_large_boundaries() {
    let k = Dom::ZZ;
    let mut coefficients = vec![];
    for bits in [
        0usize, 1, 31, 32, 63, 64, 65, 127, 128, 511, 512, 1024, 4096,
    ] {
        for offset in [-1, 0, 1] {
            let value = (BigInt::from(1) << bits) + BigInt::from(offset);
            coefficients.push(Coef::Int(value.clone()));
            coefficients.push(Coef::Int(-value));
            coefficients.push(k.zero());
            let expected = dup_abs(&coefficients, &k)
                .iter()
                .fold(k.zero(), |a, b| k.add(&a, b));
            assert_eq!(dup_l1_norm(&coefficients, &k), expected);
        }
    }
    assert_eq!(dup_l1_norm(&[], &k), k.zero());
}

#[test]
fn other_domains_keep_generic_norm_arithmetic() {
    for k in [Dom::QQ, Dom::RR(53)] {
        let f = [-7, 0, 1, -9].map(|value| k.from_int(value));
        let expected = dup_abs(&f, &k).iter().fold(k.zero(), |a, b| k.add(&a, b));
        assert_eq!(dup_l1_norm(&f, &k), expected);
        assert_eq!(dup_l1_norm(&[], &k), k.zero());
    }
}
