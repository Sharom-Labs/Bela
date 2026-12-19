use super::*;
use crate::densearith::dup_mul;

fn mul(a: &[BigInt], b: &[BigInt]) -> Vec<BigInt> {
    let to = |v: &[BigInt]| v.iter().cloned().map(Coef::Int).collect::<Vec<_>>();
    dup_mul(&to(a), &to(b), &Dom::ZZ)
        .into_iter()
        .map(|c| match c {
            Coef::Int(n) => n,
            _ => unreachable!(),
        })
        .collect()
}

fn random(state: &mut u64, deg: usize, bits: u32) -> Vec<BigInt> {
    (0..=deg)
        .map(|i| {
            let mut x = BigInt::zero();
            for _ in 0..bits.div_ceil(32) {
                *state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                x = (x << 32) + (*state >> 32);
            }
            if i == 0 {
                x + 1
            } else {
                x - (BigInt::one() << (bits - 1))
            }
        })
        .collect()
}

fn at_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let old = bela_par::set_thread_override(Some(n));
    let r = f();
    bela_par::set_thread_override(old);
    r
}

/// Waves of primes give the serial gcd, including an unlucky first
/// prime (the cofactors share `x + 1` modulo 2147483647, so its image
/// has too high a degree and later primes restart the CRT) and a
/// prime skipped for dividing a leading coefficient.
#[test]
fn parallel_gcds_equal_serial() {
    let mut s = 7u64;
    let h = random(&mut s, 60, 200);
    let p1 = BigInt::from(2147483647u64);
    let p2 = BigInt::from(2147483629u64);
    let a = mul(&random(&mut s, 70, 64), &[BigInt::one(), BigInt::one()]);
    let b = mul(
        &random(&mut s, 65, 64),
        &[BigInt::one(), BigInt::one() + &p1],
    );
    let mut c = random(&mut s, 50, 64);
    c[0] = &p2 * 3;
    let cases = [
        (mul(&h, &a), mul(&h, &b)),
        (mul(&h, &c), mul(&h, &a)),
        (random(&mut s, 120, 300), random(&mut s, 110, 300)),
    ];
    for (f, g) in &cases {
        let serial = at_threads(1, || primitive_gcd(f, g));
        for k in [2, 4] {
            let before = bela_par::regions_run();
            let par = at_threads(k, || primitive_gcd(f, g));
            assert!(bela_par::regions_run() > before, "no region");
            assert_eq!(par, serial);
        }
    }
    assert_eq!(
        at_threads(1, || primitive_gcd(&cases[0].0, &cases[0].1)).map(|v| v.len()),
        Some(61)
    );
}
