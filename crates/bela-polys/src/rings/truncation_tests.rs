use super::*;

#[test]
fn word_balanced_remainders_match_the_arbitrary_precision_formula() {
    let magnitudes = [
        BigInt::from(0),
        BigInt::from(1),
        BigInt::from(i64::MAX) + 1,
        BigInt::from(u64::MAX),
        BigInt::from(u64::MAX) + 1,
        (BigInt::from(1) << 129usize) + 17,
    ];
    let moduli: Vec<BigInt> = [1, 2, 3, 4, 17, 65537, u64::MAX]
        .into_iter()
        .map(BigInt::from)
        .chain(std::iter::once(BigInt::from(1) << 128usize))
        .collect();
    for magnitude in magnitudes {
        for coefficient in [magnitude.clone(), -magnitude] {
            for modulus in &moduli {
                for modulus in [modulus.clone(), -modulus] {
                    let remainder = coefficient.mod_floor(&modulus);
                    let expected = if remainder > modulus.div_floor(&BigInt::from(2)) {
                        remainder - &modulus
                    } else {
                        remainder
                    };
                    let actual = trunc_ground_coefficient(
                        &Dom::ZZ,
                        &Coef::Int(coefficient.clone()),
                        &Coef::Int(modulus.clone()),
                    )
                    .unwrap();
                    assert_eq!(actual, Coef::Int(expected), "c={coefficient}, p={modulus}");
                }
            }
        }
    }
}
