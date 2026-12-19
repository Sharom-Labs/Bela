use super::*;
use crate::euclidtools::dup_prs_resultant;
use crate::rings::{Gen, NamedGen};

fn ring() -> Arc<PolyRing> {
    PolyRing::new(vec![Gen(Arc::new(NamedGen("u".into())))], Dom::ZZ)
}

fn coefs(p: &[UPoly], ring: &Arc<PolyRing>) -> Vec<Coef> {
    p.iter()
        .map(|c| {
            Coef::Poly(Arc::new(SPoly::from_terms(
                ring,
                c.iter()
                    .enumerate()
                    .filter(|(_, v)| !v.is_zero())
                    .map(|(i, v)| (vec![i], Coef::Int(v.clone()))),
            )))
        })
        .collect()
}

fn old_bound(f: &[UPoly], g: &[UPoly]) -> BigInt {
    let rows = |p: &[UPoly]| p.iter().map(|c| l1(c).pow(2)).sum::<BigInt>();
    rows(f).pow((g.len() - 1) as u32) * rows(g).pow((f.len() - 1) as u32)
}

fn check(f: &[UPoly], g: &[UPoly]) {
    let ring = ring();
    let k = Dom::Poly(ring.clone());
    let (fc, gc) = (coefs(f, &ring), coefs(g, &ring));
    let expected = dup_prs_resultant(&fc, &gc, &k).unwrap().0;
    assert_eq!(
        dup_resultant_univariate_ground(&fc, &gc, &k),
        Some(expected.clone())
    );
    let h2 = resultant_bound_squared(f, g);
    assert!(h2 <= old_bound(f, g));
    let (r, den) = to_dense(&[expected]).unwrap();
    assert!(den.is_one());
    assert!(r[0].len() - 1 <= resultant_degree(f, g));
    for c in &r[0] {
        assert!(c * c <= h2);
    }
}

#[test]
fn seeded_and_adversarial_bounds() {
    let mut state = 0x123456789abcdefu64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for trial in 0..90 {
        let n = 3 + (next() % 3) as usize;
        let m = 8 - n;
        let mut make = |degree| {
            (0..=degree)
                .map(|_| {
                    let du = (next() % 4) as usize;
                    let mut c: UPoly = (0..=du)
                        .map(|_| BigInt::from((next() % 11) as i64 - 5))
                        .collect();
                    // Sparse, signed, and coefficients far beyond word size.
                    if trial % 5 == 0 {
                        for v in &mut c {
                            *v <<= 80;
                        }
                    }
                    while c.len() > 1 && c.last().unwrap().is_zero() {
                        c.pop();
                    }
                    c
                })
                .collect::<Vec<_>>()
        };
        let (mut f, mut g) = (make(n), make(m));
        f[0][0] += 7;
        g[0][0] += 7;
        if trial % 9 == 0 {
            // A shared v factor: the bound must also certify zero.
            *f.last_mut().unwrap() = vec![BigInt::zero()];
            *g.last_mut().unwrap() = vec![BigInt::zero()];
        }
        check(&f, &g);
        if trial % 10 == 0 {
            check(&g, &f);
        }
    }
    // Enormous/small natural v radii, exercising both search directions
    // and the bounded search endpoint. u-dependent leading coefficients
    // vanish at early interpolation points; one vanishes modulo prime #1.
    for (reverse, height) in [(false, 300), (true, 300), (false, 4096)] {
        let mut f = vec![vec![BigInt::zero()]; 5];
        let mut g = f.clone();
        f[0] = vec![0.into(), BigInt::from(2147483647u64)];
        f[4] = vec![BigInt::one() << height, (-1).into()];
        g[0] = vec![(-1).into(), 1.into()];
        g[3] = vec![BigInt::one() << (height * 7 / 10)];
        g[4] = vec![1.into()];
        if reverse {
            f.reverse();
            g.reverse();
        }
        check(&f, &g);
    }
    // Identical inputs and a constant-in-u resultant.
    let f = vec![
        vec![1.into()],
        vec![0.into()],
        vec![0.into()],
        vec![0.into()],
        vec![1.into()],
    ];
    check(&f, &f);
    let mut g = f.clone();
    g[4][0] = 2.into();
    check(&f, &g);
}

fn linear_product(n: usize) -> UPoly {
    let mut p = vec![BigInt::one()];
    for i in 1..=n {
        let mut q = vec![BigInt::zero(); p.len() + 1];
        for (j, c) in p.iter().enumerate() {
            q[j] += c * i;
            q[j + 1] += c;
        }
        p = q;
    }
    p
}

fn lrt(n: usize) -> (Vec<UPoly>, Vec<UPoly>) {
    let p = linear_product(n);
    let f = p.iter().rev().map(|c| vec![c.clone()]).collect();
    let g = (0..n)
        .rev()
        .map(|j| {
            vec![
                if j == 2 {
                    BigInt::one()
                } else {
                    BigInt::zero()
                },
                -(&p[j + 1] * (j + 1)),
            ]
        })
        .collect();
    (f, g)
}

fn real_imag(p: &UPoly) -> (Vec<UPoly>, Vec<UPoly>) {
    let n = p.len() - 1;
    let mut f = vec![vec![BigInt::zero()]; n + 1];
    let mut g = f.clone();
    for (j, c) in p.iter().enumerate() {
        let mut binom = BigInt::one();
        for v in 0..=j {
            let target = if v % 2 == 0 { &mut f[v] } else { &mut g[v] };
            target.resize(j - v + 1, BigInt::zero());
            target[j - v] += c * &binom * if v % 4 < 2 { 1 } else { -1 };
            binom = binom * (j - v) / (v + 1);
        }
    }
    for p in [&mut f, &mut g] {
        while p.last().unwrap().iter().all(|v| v.is_zero()) {
            p.pop();
        }
        p.reverse();
    }
    (f, g)
}

#[test]
fn total_degree_and_scaled_height_improve() {
    let (f, g) = lrt(40);
    assert_eq!(resultant_bound_squared(&f, &g), old_bound(&f, &g));
    let (f, g) = lrt(16);
    assert!(resultant_bound_squared(&f, &g).bits() < old_bound(&f, &g).bits() * 3 / 4);
    let (f, g) = real_imag(&linear_product(16));
    assert_eq!(resultant_degree(&f, &g), 256);
    assert_eq!(16 * deg_u(&g) + 15 * deg_u(&f), 480);
    let (f, g) = real_imag(&linear_product(5));
    check(&f, &g);
}

fn at_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let old = bela_par::set_thread_override(Some(n));
    let r = f();
    bela_par::set_thread_override(old);
    r
}

/// The `(prime, point)` grid on the pool gives the serial images: also
/// with skipped points (the leading coefficients vanish at `u = 1` and
/// `u = 3`) and skipped primes (`lc` divisible by the two largest 31-bit
/// primes).
#[test]
fn parallel_resultants_equal_serial() {
    let (mut f2, mut g2) = real_imag(&linear_product(12));
    f2[0] = vec![-BigInt::one(), BigInt::one()];
    g2[0] = vec![BigInt::from(-3), BigInt::one()];
    let (mut f3, g3) = lrt(30);
    f3[0] = vec![BigInt::from(2147483647u64 * 2147483629u64)];
    let cases = [real_imag(&linear_product(16)), lrt(40), (f2, g2), (f3, g3)];
    for (f, g) in &cases {
        let d = resultant_degree(f, g);
        let h2 = resultant_bound_squared(f, g);
        let serial = at_threads(1, || reconstruct(f, g, d, &h2)).unwrap();
        for k in [2, 4] {
            let before = bela_par::regions_run();
            let par = at_threads(k, || reconstruct(f, g, d, &h2)).unwrap();
            assert!(bela_par::regions_run() > before, "no region");
            assert_eq!(par.modulus, serial.modulus);
            assert_eq!(par.values, serial.values);
        }
    }
}
