//! The fast norms equal the ordered PRS norm on random inputs.

use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;

use super::*;

/// A deterministic generator (splitmix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A small rational, sometimes zero, sometimes with a denominator,
    /// sometimes large.
    fn rat(&mut self, zero_odds: u64) -> BigRational {
        if self.below(zero_odds) == 0 {
            return BigRational::zero();
        }
        let mut num = BigInt::from(self.below(19) as i64 - 9);
        if self.below(8) == 0 {
            num *= BigInt::from(self.next() >> 4);
        }
        let den = if self.below(4) == 0 {
            BigInt::from(self.below(12) + 1)
        } else {
            BigInt::from(1)
        };
        BigRational::new(num, den)
    }

    /// A reduced element of `QQ<a>` (degree below `n`).
    fn anp(&mut self, n: usize) -> Coef {
        if self.below(5) == 0 {
            return Coef::Alg(Arc::new(vec![]));
        }
        let len = 1 + self.below(n as u64) as usize;
        let mut v: Vec<BigRational> = (0..len).map(|_| self.rat(3)).collect();
        while v.first().is_some_and(|c| c.is_zero()) {
            v.remove(0);
        }
        Coef::Alg(Arc::new(v))
    }

    /// A dense polynomial of degree `deg` in each variable, with full
    /// coefficients of small height.
    fn dense(&mut self, u: usize, deg: usize, n: usize) -> Dmp {
        if u == 0 {
            let v = (0..=deg)
                .map(|_| {
                    let a = (0..n)
                        .map(|_| BigRational::from_integer(BigInt::from(1 + self.below(9) as i64)))
                        .collect();
                    Coef::Alg(Arc::new(a))
                })
                .collect();
            return Dmp::L(v);
        }
        Dmp::N((0..=deg).map(|_| self.dense(u - 1, deg, n)).collect())
    }

    fn poly(&mut self, u: usize, deg: usize, n: usize) -> Dmp {
        let len = 1 + self.below(deg as u64 + 1) as usize;
        if u == 0 {
            let v: Vec<Coef> = (0..len).map(|_| self.anp(n)).collect();
            return Dmp::L(strip_alg(v));
        }
        let v = (0..len).map(|_| self.poly(u - 1, deg, n)).collect();
        crate::densebasic::dmp_strip(Dmp::N(v), u)
    }
}

fn strip_alg(mut v: Vec<Coef>) -> Vec<Coef> {
    while v.first().is_some_and(|c| c.is_zero()) {
        v.remove(0);
    }
    v
}

fn rats(v: &[i64]) -> Vec<BigRational> {
    v.iter()
        .map(|&c| BigRational::from_integer(c.into()))
        .collect()
}

/// Minimal polynomials of degrees 2, 3, 4 and 6, and some non-monic and
/// non-integral ones (the identity needs no irreducibility).
fn moduli() -> Vec<Vec<BigRational>> {
    let mut out = vec![
        rats(&[1, 0, 1]),     // I
        rats(&[1, 0, -2]),    // sqrt(2)
        rats(&[1, -1, -1]),   // golden ratio
        rats(&[3, 2, -7]),    // non-monic
        rats(&[1, 0, 0, -2]), // 2**(1/3)
        rats(&[1, -3, 1, 4]),
        rats(&[1, 0, -10, 0, 1]),           // sqrt(2) + sqrt(3)
        rats(&[1, 0, 0, 0, 1]),             // 8th root of unity
        rats(&[2, -1, 0, 5, 3]),            // non-monic
        rats(&[1, 0, -6, -4, 12, -24, -4]), // sqrt(2) + 2**(1/3)
        rats(&[1, -1, 1, -1, 1, -1, 1]),    // 14th roots of unity
    ];
    out.push(vec![
        BigRational::new(2.into(), 3.into()),
        BigRational::from_integer(0.into()),
        BigRational::new((-5).into(), 7.into()),
        BigRational::from_integer(1.into()),
    ]);
    out
}

fn check(f: &Dmp, u: usize, modulus: &[BigRational]) {
    let prs = prs_norm(f, u, modulus).unwrap();
    let fast = fast_norm(f, u, modulus).expect("a fast path applies");
    assert_eq!(fast, prs, "f = {f:?}, modulus = {modulus:?}");
}

#[test]
fn univariate_norms_match_prs() {
    let mut rng = Rng(1);
    for modulus in moduli() {
        let n = modulus.len() - 1;
        for _ in 0..40 {
            let f = rng.poly(0, 6, n);
            check(&f, 0, &modulus);
        }
    }
}

#[test]
fn bivariate_norms_match_prs() {
    let mut rng = Rng(2);
    for modulus in moduli() {
        let n = modulus.len() - 1;
        let reps = if n > 4 { 6 } else { 20 };
        for _ in 0..reps {
            let f = rng.poly(1, 3, n);
            check(&f, 1, &modulus);
        }
    }
}

#[test]
fn trivariate_norms_match_prs() {
    let mut rng = Rng(3);
    for modulus in moduli() {
        let n = modulus.len() - 1;
        let reps = if n > 4 { 2 } else { 6 };
        for _ in 0..reps {
            let f = rng.poly(2, 2, n);
            check(&f, 2, &modulus);
        }
    }
}

#[test]
fn degenerate_norms_match_prs() {
    for modulus in moduli() {
        let n = modulus.len() - 1;
        let one = Coef::Alg(Arc::new(rats(&[1])));
        let generator = Coef::Alg(Arc::new(rats(&[1, 0])));
        let zero = Coef::Alg(Arc::new(vec![]));
        for u in 0..3 {
            let wrap = |v: Vec<Coef>| {
                let mut f = Dmp::L(strip_alg(v));
                for l in 1..=u {
                    f = crate::densebasic::dmp_strip(Dmp::N(vec![f]), l);
                }
                f
            };
            for v in [
                vec![],
                vec![one.clone()],
                vec![generator.clone()],
                vec![generator.clone(), zero.clone(), one.clone()],
                vec![one.clone(), generator.clone()],
                vec![Coef::Alg(Arc::new(rats(&vec![1; n]))), zero.clone()],
            ] {
                check(&wrap(v), u, &modulus);
            }
        }
    }
}

/// `f(())` with the calling thread's region size set to `n`.
fn at_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let old = bela_par::set_thread_override(Some(n));
    let r = f();
    bela_par::set_thread_override(old);
    r
}

/// The parallel norm (the `(prime, point)` grid) is the serial one, on
/// inputs large enough to use the pool (1-4 primes, 1-3 variables), with
/// a leading coefficient that rules out some primes.
#[test]
fn parallel_norms_equal_serial() {
    let mut rng = Rng(11);
    let cases: &[(&[i64], usize, usize)] = &[
        (&[1, 0, -10, 0, 1], 0, 64),
        (&[1, 0, -6, -4, 12, -24, -4], 0, 32),
        (&[1, 0, -10, 0, 1], 1, 8),
        (&[1, 0, -6, -4, 12, -24, -4], 1, 6),
        (&[1, 0, 0, -2], 2, 4),
        // lc(g) = 2147483647 * 2147483629, two 31-bit primes: skipped.
        (&[4611685975477714963, 0, 0, -3], 1, 8),
    ];
    for &(m, u, deg) in cases {
        let modulus = rats(m);
        let n = modulus.len() - 1;
        let f = rng.dense(u, deg, n);
        let parts = alg_parts(&f, u, n).unwrap();
        let serial = at_threads(1, || modular::norm(&parts, u, &modulus).unwrap());
        for k in [2, 4] {
            let before = bela_par::regions_run();
            let par = at_threads(k, || modular::norm(&parts, u, &modulus).unwrap());
            assert!(
                par == serial,
                "{m:?} u={u} deg={deg}: differs at {k} threads"
            );
            assert!(
                bela_par::regions_run() > before,
                "{m:?} u={u} deg={deg}: no region"
            );
        }
    }
}
