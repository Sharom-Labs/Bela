use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Zero as _};

use super::*;
use crate::primetest::{jacobi, lucas_sequence};

/// Compute only the `_lucas_sequence` forms with a corresponding ladder.
fn reference(n: &BigInt, p: i64, q: i64) -> (Option<(bool, bool)>, Option<bool>) {
    let np1: BigInt = n + 1;
    let s = np1.trailing_zeros().unwrap();
    let (pb, qb) = (BigInt::from(p), BigInt::from(q));
    let (u, v, mut qk) = lucas_sequence(n, &pb, &qb, &(&np1 >> s));
    let plain_and_strong = (p == 1).then(|| {
        let plain = lucas_sequence(n, &pb, &qb, &np1).0.is_zero();
        let strong = u.is_zero() || v.is_zero() || {
            let mut v = v.clone();
            let mut hit = false;
            for _ in 1..s {
                v = (&v * &v - BigInt::from(2) * &qk).mod_floor(n);
                if v.is_zero() {
                    hit = true;
                    break;
                }
                qk = (&qk * &qk) % n;
            }
            hit
        };
        (plain, strong)
    });
    let extra = (q == 1).then(|| {
        (u.is_zero() && (v == BigInt::from(2) || v == n - 2)) || {
            let mut v = v;
            let mut hit = false;
            for _ in 1..s {
                if v.is_zero() {
                    hit = true;
                    break;
                }
                v = (&v * &v - 2u32).mod_floor(n);
            }
            hit
        }
    });
    (plain_and_strong, extra)
}

fn candidates(full: bool) -> Vec<BigInt> {
    let mut out = vec![];
    let mut x = 0x9e3779b97f4a7c15u64;
    for bits in [65u32, 80, 127, 128, 129, 200, 521, 607] {
        let base: BigInt = (BigInt::one() << bits) - 1;
        out.push(base.clone());
        let offsets = [3u32, 5, 7, 9, 15, 17, 39, 45, 57];
        for c in offsets
            .into_iter()
            .take(if full { offsets.len() } else { 1 })
        {
            out.push((BigInt::one() << bits) - c);
        }
        for sample in 0..20 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            if full || sample == 0 {
                let r = BigInt::from(x) * BigInt::from(x | 1);
                out.push((&base - (r % &base) * 2) | BigInt::one());
            }
        }
    }
    // primes of the forms 2^p - 1 and 2^p - c, and products of primes
    out.push((BigInt::one() << 521) - 1);
    out.push((BigInt::one() << 607) - 1);
    out.push(BigInt::from(18446744073709551557u64) * BigInt::from(18446744073709551533u64));
    out.retain(|n| n.sign() == num_bigint::Sign::Plus && n.bits() > 64 && n.is_odd());
    out
}

#[test]
fn ladders_match_lucas_sequence() {
    // One Mersenne, near-boundary and seeded odd input per width, plus
    // the known primes and semiprime. Keep every ladder/base per input.
    assert!(check_ladders(candidates(false)) > 100);
}

#[test]
#[ignore = "nightly: replay the full Lucas and Miller ladder corpus"]
fn ladders_match_lucas_sequence_corpus() {
    assert!(check_ladders(candidates(true)) > 500);
}

fn check_ladders(candidates: Vec<BigInt>) -> usize {
    let mut checked = 0;
    for n in candidates {
        let nu = n.magnitude();
        for (p, q) in [
            (1i64, -1i64),
            (1, 2),
            (1, -3),
            (1, 5),
            (3, 1),
            (4, 1),
            (7, 1),
        ] {
            let d = BigInt::from(p * p - 4 * q);
            if jacobi(&d, &n) == 0 || !n.gcd(&d).is_one() {
                continue;
            }
            let (plain_and_strong, extra) = reference(&n, p, q);
            if p == 1 {
                let (plain, strong) = plain_and_strong.unwrap();
                assert_eq!(lucas(nu, q), plain, "lucas n={n} q={q}");
                assert_eq!(strong_lucas(nu, q), strong, "strong n={n} q={q}");
            }
            if q == 1 {
                assert_eq!(
                    extra_strong_lucas(nu, p as u64),
                    extra.unwrap(),
                    "extra n={n} p={p}"
                );
            }
            checked += 1;
        }
        for a in [2u64, 3, 1 << 40] {
            let ab = BigInt::from(a);
            let nm1: BigInt = &n - 1;
            let s = nm1.trailing_zeros().unwrap();
            let mut x = ab.modpow(&(&nm1 >> s), &n);
            let mut want = x.is_one() || x == nm1;
            for _ in 1..s {
                if want {
                    break;
                }
                x = (&x * &x) % &n;
                if x == nm1 {
                    want = true;
                }
                if x.is_one() {
                    break;
                }
            }
            assert_eq!(strong_prp_word(nu, a), want, "mr n={n} a={a}");
        }
    }
    checked
}
