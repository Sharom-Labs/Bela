use super::*;
use num_traits::One as _;

#[test]
fn dense_limbs_and_carry_chains() {
    use num_bigint::Sign;
    let mut seed = 81693u64;
    for qlen in [1, 2, 4, 16, 64] {
        for dlen in [2, 3, 8, 31, 129] {
            for all_ones in [false, true] {
                let mut words = |len| {
                    (0..len)
                        .map(|_| {
                            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                            if all_ones {
                                u32::MAX
                            } else {
                                (seed >> 32) as u32 | 1
                            }
                        })
                        .collect()
                };
                let q = BigInt::new(Sign::Plus, words(qlen));
                let d = BigInt::new(Sign::Plus, words(dlen));
                for shift in [0, 63, 129] {
                    let d = &d << shift;
                    assert_eq!(divide(&q * &d, &d), q);
                    assert_eq!(divide(-(&q * &d), &d), -&q);
                }
            }
        }
    }
}

#[test]
fn signed_exact_quotients_and_even_divisors() {
    let mut seed = 735113u64;
    for bits in [64, 127, 128, 256, 1024, 8192] {
        for shift in [0, 1, 63, 64, 257] {
            for sign in [-1, 1] {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                let d = ((BigInt::one() << bits) + BigInt::from(seed | 1)) << shift;
                for q in [
                    BigInt::one(),
                    (BigInt::one() << (bits + 7)) + seed,
                    BigInt::zero(),
                ] {
                    let q = q * sign;
                    assert_eq!(divide(&q * &d, &d), q);
                    assert_eq!(divide(&q * &d, &(-&d)), -q);
                }
            }
        }
    }
}
