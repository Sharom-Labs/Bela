use super::*;
use num_integer::Integer as _;

fn lcg(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s
}

fn rand_big(s: &mut u64, words: usize) -> BigUint {
    let digits: Vec<u32> = (0..words * 2).map(|_| (lcg(s) >> 32) as u32).collect();
    BigUint::new(digits)
}

#[test]
fn matches_binary_gcd() {
    let mut s = 7u64;
    for i in 0..400 {
        let g = rand_big(&mut s, 1 + i % 7);
        let a = rand_big(&mut s, 1 + (i * 3) % 23) * &g;
        let b = rand_big(&mut s, 1 + (i * 5) % 29) * &g;
        assert_eq!(gcd_biguint(&a, &b), a.gcd(&b), "case {i}");
        assert_eq!(gcd_biguint(&b, &a), a.gcd(&b), "case {i}");
    }
    let a = num_traits::pow(BigUint::from(720u32), 9991);
    let b = num_traits::pow(BigUint::from(480u32), 1234);
    assert_eq!(gcd_biguint(&a, &b), a.gcd(&b));
    let z = BigUint::zero();
    assert_eq!(gcd_biguint(&a, &z), a);
    assert_eq!(gcd_biguint(&z, &z), z);
}

#[test]
fn equal_sized_operands_take_lehmer_steps() {
    let mut s = 11u64;
    for i in 0..2000 {
        let words = 2 + i % 40;
        let g = rand_big(&mut s, 1 + i % 3);
        let a = rand_big(&mut s, words) * &g;
        let b = rand_big(&mut s, words) * &g + (i as u64 % 2);
        assert_eq!(gcd_biguint(&a, &b), a.gcd(&b), "case {i}");
    }
}

#[test]
fn fibonacci_worst_case() {
    let (mut f0, mut f1) = (BigUint::one(), BigUint::one());
    for _ in 0..3000 {
        let f2 = &f0 + &f1;
        f0 = std::mem::replace(&mut f1, f2);
    }
    assert_eq!(gcd_biguint(&f1, &f0), BigUint::one());
}

#[test]
fn reduces_rationals() {
    let (n, d) = reduce(BigInt::from(-6), BigInt::from(-4));
    assert_eq!((n, d), (BigInt::from(3), BigInt::from(2)));
    let (n, d) = reduce(BigInt::from(6), BigInt::from(-4));
    assert_eq!((n, d), (BigInt::from(-3), BigInt::from(2)));
    let (n, d) = mul_reduced(
        &BigInt::from(-4),
        &BigInt::from(9),
        &BigInt::from(3),
        &BigInt::from(8),
    );
    assert_eq!((n, d), (BigInt::from(-1), BigInt::from(6)));
}

#[test]
fn henrici_sums_match_reduced_cross_sums() {
    let mut s = 3u64;
    let rat = |s: &mut u64, i: usize| {
        let common = BigInt::from(rand_big(s, 1 + i % 2)) + 1;
        let n = BigInt::from(rand_big(s, 1 + i % 3)) - BigInt::from(rand_big(s, 1));
        let d = BigInt::from(rand_big(s, 1 + i % 4)) * &common + 1;
        reduce(n, d * if i % 3 == 0 { common } else { BigInt::one() })
    };
    for i in 0..600 {
        let (a, b) = rat(&mut s, i);
        let (c, d) = if i % 5 == 0 {
            (-&a, b.clone())
        } else {
            rat(&mut s, i + 1)
        };
        let expected = reduce(&a * &d + &c * &b, &b * &d);
        assert_eq!(add_reduced(&a, &b, &c, &d), expected, "case {i}");
    }
}
