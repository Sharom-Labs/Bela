//! Tests of sparse Hensel lifting, ported from the reference
//! implementation's `sympy/polys/tests/test_sparsehensel.py`.

use std::sync::Arc;

use num_bigint::BigInt;

use super::field::{BigPrime, Field, M61, Mersenne61, Rng};
use super::mdp::MdpSolver;
use super::poly::{Ctx, Sp};
use super::{Fail, HenselLifting, STATS, Stats, lift, set_hensel_lifting};
use crate::densebasic::{Dmp, dmp_ground_lc, dmp_lc};
use crate::densetools::dmp_ground_primitive;
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::factortools::{
    Factors, dmp_neg, dmp_zz_factor, dmp_zz_factor_rust, dmp_zz_mignotte_bound, dmp_zz_wang,
    dmp_zz_wang_hensel_lifting, dmp_zz_wang_lead_coeffs, dmp_zz_wang_test_points,
    dup_zz_factor_sqf, sort_dmp_factors,
};
use crate::primes::nextprime;
use crate::rings::{Gen, PolyRing, SPoly};
use crate::specialpolys::{W_1, parse};

/// The solver counts since the last call.
fn take_stats() -> Stats {
    STATS.with(|s| s.replace(Stats::default()))
}

const LETTERS: &str = "abcdefghijkl";

fn ring(n: usize) -> Arc<PolyRing> {
    PolyRing::new(
        (0..n).map(|i| Gen::named(&format!("x{i}"))).collect(),
        Dom::ZZ,
    )
}

/// A polynomial in `x0, ..., x{n-1}` written as a sum of terms.
fn sp(n: usize, src: &str) -> SPoly {
    let mut s = src.to_string();
    for i in (0..n).rev() {
        s = s.replace(&format!("x{i}"), &LETTERS[i..=i]);
    }
    parse(&ring(n), &LETTERS[..n], &s)
}

fn poly(n: usize, src: &str) -> Dmp {
    sp(n, src).to_dense()
}

fn product(fs: &[SPoly]) -> SPoly {
    fs[1..].iter().fold(fs[0].clone(), |a, g| a.mul(g))
}

/// Primitive, with a positive leading coefficient.
fn normal(g: &Dmp, u: usize) -> Dmp {
    let (_, g) = dmp_ground_primitive(g, u, &Dom::ZZ).unwrap();
    if dmp_ground_lc(&g, u, &Dom::ZZ).as_int() < &BigInt::from(0) {
        dmp_neg(&g, u, &Dom::ZZ)
    } else {
        g
    }
}

type Config = (Dmp, Vec<Vec<Coef>>, Vec<Dmp>, Vec<Coef>, BigInt);

/// The inputs of the lifting step of Wang's algorithm for `f` at `a`.
fn wang_config(f: &Dmp, a: &[i64], u: usize) -> PResult<Config> {
    let a: Vec<Coef> = a.iter().map(|&x| Coef::Int(x.into())).collect();
    let (ct, t) = dmp_zz_factor(&dmp_lc(f, u), u - 1)?;
    let (cs, s, es) = dmp_zz_wang_test_points(f, &t, ct.as_int(), &a, u)?;
    let (_, h) = dup_zz_factor_sqf(&s)?;
    let (f, h, lc) = dmp_zz_wang_lead_coeffs(f, &t, &cs, &es, &h, &a, u)?;
    let p = nextprime(&dmp_zz_mignotte_bound(&f, u));
    Ok((f, h, lc, a, p))
}

fn sparse<F: Field>(k: F, c: &Config, u: usize, seed: u64) -> PResult<Vec<Dmp>> {
    lift(k, &c.0, &c.1, &c.2, &c.3, u, seed).expect("no fallback")
}

fn sparse61(c: &Config, u: usize) -> PResult<Vec<Dmp>> {
    sparse(Mersenne61, c, u, super::SEED)
}

const G7: &str = "x2 + x0*x1*x3 + x0**2*x1**2*x4 + x0**3*x1**3*x5 + x0**4*x1**4*x6";

const KERR7: &str = "40*x0**8*x4*x6 + 16*x0**8*x5 - 16*x0**7*x2*x4*x6 - 16*x0**7*x2*x5
    + 12*x0**6*x1**2*x3*x5 + 72*x0**6*x1**2*x4**3*x6
    + 16*x0**6*x1**2*x4**2*x5 + 32*x0**6*x1**2*x4*x6**3
    + 8*x0**6*x1**2*x4*x6 + 28*x0**6*x1**2*x5
    - 16*x0**5*x1**2*x2*x4**3*x6 - 32*x0**5*x1**2*x2*x4**2*x5
    + 6*x0**4*x1**4*x3**2*x5 + 24*x0**4*x1**4*x3*x5
    + 24*x0**4*x1**4*x4**5*x6 + 8*x0**4*x1**4*x4**4*x5
    + 64*x0**4*x1**4*x4**3*x6**3 + 8*x0**4*x1**4*x4**3*x6
    + 16*x0**4*x1**4*x4**2*x5 + 32*x0**4*x1**4*x4*x6**3
    - 32*x0**4*x1**4*x4*x6 + 18*x0**4*x1**4*x5
    + 16*x0**3*x1**4*x2*x4**5*x6 - 16*x0**3*x1**4*x2*x4**4*x5
    + x0**2*x1**6*x3**3*x5 + 9*x0**2*x1**6*x3**2*x5
    + 15*x0**2*x1**6*x3*x5 - 8*x0**2*x1**6*x4**7*x6
    + 32*x0**2*x1**6*x4**5*x6**3 - 8*x0**2*x1**6*x4**5*x6
    + 8*x0**2*x1**6*x4**4*x5 + 64*x0**2*x1**6*x4**3*x6**3
    - 64*x0**2*x1**6*x4**3*x6 + 7*x0**2*x1**6*x5
    + 16*x0*x1**6*x2*x4**7*x6 + x1**8*x3**3*x5 + 3*x1**8*x3**2*x5
    + 3*x1**8*x3*x5 - 8*x1**8*x4**7*x6 + 32*x1**8*x4**5*x6**3
    - 32*x1**8*x4**5*x6 + x1**8*x5";

/// What `trigsimp` factors for another Kerr component (the irreducible
/// polynomial of the minimal working example).
const KERR5: &str = "9*x0**8 - 6*x0**7*x2 - 15*x0**6*x1**2*x4**2 + 24*x0**6*x1**2
    + 10*x0**5*x1**2*x2*x4**2 - 10*x0**5*x1**2*x2 + 7*x0**4*x1**4*x3**4
    - 4*x0**4*x1**4*x4**4 - 7*x0**4*x1**4*x4**2 + 11*x0**4*x1**4
    - 2*x0**3*x1**4*x2*x3**4 + 5*x0**2*x1**6*x3**4*x4**2
    + 2*x0**2*x1**6*x3**4 - 2*x0**2*x1**6*x4**6 + 2*x0**2*x1**6*x4**4
    + 2*x0**2*x1**6*x4**2 - 2*x0**2*x1**6 + 2*x0*x1**6*x2*x3**6
    + 5*x1**8*x3**4*x4**2 - 5*x1**8*x3**4 - 2*x1**8*x4**6
    + 6*x1**8*x4**4 - 6*x1**8*x4**2 + 2*x1**8";

#[test]
fn agrees_with_wang_on_w1() {
    take_stats();
    let f = parse(&ring(3), W_1.0, W_1.1).to_dense();
    let c = wang_config(&f, &[-14, 3], 2).unwrap();
    assert_eq!(c.1.len(), 3);
    let wang = dmp_zz_wang_hensel_lifting(&c.0, &c.1, &c.2, &c.3, &c.4, 2).unwrap();
    assert_eq!(sparse61(&c, 2).unwrap(), wang);
    // the result does not depend on the random choices or the prime
    for seed in 0..5 {
        assert_eq!(sparse(Mersenne61, &c, 2, seed).unwrap(), wang);
    }
    let big = BigPrime::new(nextprime(&(BigInt::from(1) << 80)));
    assert_eq!(sparse(big, &c, 2, 7).unwrap(), wang);
    let s = take_stats();
    assert!(s.fallback == 0 && s.sparse > 0, "{s:?}");
}

#[test]
fn zero_evaluation_points() {
    take_stats();
    // With zero in the evaluation point the supports of consecutive Taylor
    // coefficients are unrelated, so the strong SHL assumption fails and
    // the MDPs are solved with Zippel's interpolation (MDSolver).
    let fs = [
        sp(4, "x0**2*x1 + 2*x0**2 + x2*x3 + 3*x1 + 1"),
        sp(4, "x0**2*x3 - 3*x0**2 - x1*x2**2 + 2*x2 + 5"),
        sp(4, "x0*x2 + 5*x0 + x1*x3**2 + 7"),
    ];
    let f = product(&fs).to_dense();
    let mut expected: Vec<Dmp> = fs.iter().map(|g| normal(&g.to_dense(), 3)).collect();
    expected.sort_by(crate::factortools::cmp_dmp);
    let mut lifted = 0;
    'points: for a in -3..4 {
        for b in -3..4 {
            for c in -3..4 {
                if ![a, b, c].contains(&0) {
                    continue;
                }
                let Ok(config) = wang_config(&f, &[a, b, c], 3) else {
                    continue;
                };
                let mut got: Vec<Dmp> = sparse61(&config, 3)
                    .unwrap()
                    .iter()
                    .map(|g| normal(g, 3))
                    .collect();
                got.sort_by(crate::factortools::cmp_dmp);
                assert_eq!(got, expected, "point {a} {b} {c}");
                lifted += 1;
                if lifted == 5 {
                    break 'points;
                }
            }
        }
    }
    assert_eq!(lifted, 5);
    let s = take_stats();
    assert!(s.fallback == 0 && s.mdsolver > 0, "{s:?}");
}

#[test]
fn spurious_univariate_factors() {
    take_stats();
    // An irreducible polynomial in 7 variables whose univariate image at
    // this point splits; Wang's lifting takes seconds to fail.
    let c = wang_config(&poly(7, G7), &[-2, -1, -3, 3, -2, 3], 6).unwrap();
    assert_eq!(c.1.len(), 2);
    assert_eq!(sparse61(&c, 6), Err(PolyError::ExtraneousFactors));

    // A polynomial from simplify() of a Kerr metric component. Wang's
    // lifting ran for minutes at this point.
    let c = wang_config(&poly(7, KERR7), &[-1, -2, -2, 1, -1, -1], 6).unwrap();
    assert_eq!(c.1.len(), 2);
    assert_eq!(sparse61(&c, 6), Err(PolyError::ExtraneousFactors));
    let s = take_stats();
    assert!(s.fallback == 0 && s.sparse > 0, "{s:?}");
}

#[test]
fn wang_on_irreducible_polynomials() {
    take_stats();
    for (n, src) in [(7, G7), (7, KERR7), (5, KERR5)] {
        let f = poly(n, src);
        assert_eq!(dmp_zz_wang(&f, n - 1, None).unwrap(), vec![f.clone()]);
        // every few points of Wang's search, as a SymPy seed would choose
        for modulus in 2..6 {
            assert_eq!(
                dmp_zz_wang(&f, n - 1, Some(modulus)).unwrap(),
                vec![f.clone()]
            );
        }
    }
    assert_eq!(take_stats().fallback, 0);
}

#[test]
fn spurious_factors_at_many_points() {
    take_stats();
    // Every point of a small box at which the image of an irreducible
    // polynomial splits must be rejected.
    let mut rng = Xorshift(0x5eed_0007);
    for (n, src) in [(7, G7), (5, KERR5), (7, KERR7)] {
        let f = poly(n, src);
        let mut tried = 0;
        for _ in 0..400 {
            let a: Vec<i64> = (0..n - 1).map(|_| rng.range(-3, 3)).collect();
            let Ok(c) = wang_config(&f, &a, n - 1) else {
                continue;
            };
            if c.1.len() < 2 {
                continue;
            }
            assert_eq!(sparse61(&c, n - 1), Err(PolyError::ExtraneousFactors));
            tried += 1;
            if tried == 4 {
                break;
            }
        }
    }
    let s = take_stats();
    assert!(s.fallback == 0 && s.sparse > 0, "{s:?}");
}

struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform in `lo ..= hi`.
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

fn random_sparse(r: &Arc<PolyRing>, rng: &mut Xorshift, nterms: usize, deg: i64) -> SPoly {
    let n = r.ngens();
    let mut f = SPoly::zero(r);
    while f.terms.len() < nterms {
        let mut e = vec![0; n];
        for _ in 0..rng.range(0, deg) {
            e[rng.range(0, n as i64 - 1) as usize] += 1;
        }
        let c = rng.range(1, 30) * if rng.range(0, 1) == 0 { -1 } else { 1 };
        f = f.add(&SPoly::from_terms(r, [(e, Coef::Int(c.into()))]));
    }
    f
}

/// Remove `x_j` by setting its exponent to zero.
fn drop_var(f: &SPoly, j: usize) -> SPoly {
    SPoly::from_terms(
        &f.ring,
        f.terms.iter().map(|(m, c)| {
            let mut m = m.clone();
            m[j] = 0;
            (m, c.clone())
        }),
    )
}

/// A random sparse polynomial that is irreducible because it has degree one
/// in some variable and is primitive with respect to it.
fn random_irreducible(r: &Arc<PolyRing>, rng: &mut Xorshift, nterms: usize, deg: i64) -> SPoly {
    let n = r.ngens();
    loop {
        let j = rng.range(1, n as i64 - 1) as usize;
        let a = drop_var(&random_sparse(r, rng, nterms, deg), j);
        let b = drop_var(&random_sparse(r, rng, nterms, deg), j);
        if a.degree(0) <= 0 && b.degree(0) <= 0 {
            continue;
        }
        if !a.gcd(&b).unwrap().is_one() {
            continue;
        }
        let g = a.mul(&SPoly::generator(r, j)).add(&b);
        return SPoly::from_dense(r, &normal(&g.to_dense(), n - 1));
    }
}

fn expected_factors(fs: &[SPoly], u: usize) -> Factors<Dmp> {
    let mut out: Factors<Dmp> = vec![];
    for g in fs {
        let g = normal(&g.to_dense(), u);
        match out.iter_mut().find(|(h, _)| *h == g) {
            Some((_, m)) => *m += 1,
            None => out.push((g, 1)),
        }
    }
    sort_dmp_factors(&mut out);
    out
}

#[test]
fn random_sparse_products() {
    take_stats();
    // Products of random sparse irreducible factors in 3 to 8 variables.
    let mut rng = Xorshift(2025);
    for n in 3..=8 {
        let r = ring(n);
        for _ in 0..2 {
            let k = rng.range(2, 3) as usize;
            let fs: Vec<SPoly> = (0..k)
                .map(|_| random_irreducible(&r, &mut rng, 4, 4))
                .collect();
            let f = product(&fs).to_dense();
            let (coeff, factors) = dmp_zz_factor_rust(&f, n - 1).unwrap();
            assert!(coeff.as_int().magnitude() == &1u32.into());
            assert_eq!(factors, expected_factors(&fs, n - 1), "{n} variables");
        }
    }
    let s = take_stats();
    assert!(s.fallback == 0 && s.sparse > s.dense, "{s:?}");
}

#[test]
fn edge_cases() {
    take_stats();
    let cases = [
        // non-monic leading coefficients in x0
        vec![
            "x0**2*x1*x2 + 2*x1 + x3 + 1",
            "3*x0**3*x2*x4 - x1 + x2**2 + 5",
            "x0*x3**2 + x4 - 4",
        ],
        // several factors of the same degree in x0
        vec![
            "x0**2 + x1*x2 + 1",
            "x0**2 + x3*x4 - 2",
            "x0**2 + x1 + x4 + 3",
            "x0**2 - x2*x3 + 4",
        ],
        // a factor that splits for many evaluation points
        vec!["x0**2 - x1**2*x2 + 3*x1", "x0*x1 + x2*x3 + 1", "x0 - x4"],
        // factors with a common leading coefficient
        vec!["x1*x3*x0**2 + x2 + 1", "x1*x3*x0**2 + x4 - 1"],
    ];
    for case in cases {
        let fs: Vec<SPoly> = case.iter().map(|s| sp(5, s)).collect();
        let expected = expected_factors(&fs, 4);
        for content in [1, 6] {
            let f = product(&fs)
                .mul_ground(&Coef::Int(content.into()))
                .to_dense();
            let (coeff, factors) = dmp_zz_factor_rust(&f, 4).unwrap();
            assert_eq!(coeff, Coef::Int(content.into()));
            assert_eq!(factors, expected, "{case:?}");
        }
    }
    let s = take_stats();
    assert!(s.fallback == 0 && s.sparse > 0, "{s:?}");
}

fn factor_with(method: HenselLifting, f: &Dmp, u: usize) -> (Coef, Factors<Dmp>) {
    set_hensel_lifting(Some(method));
    let r = dmp_zz_factor(f, u).unwrap();
    set_hensel_lifting(None);
    r
}

#[test]
fn factor_lists_agree_with_wang() {
    take_stats();
    // Random products in 3 to 6 variables with 2 to 4 factors, factored
    // with both liftings.
    let mut rng = Xorshift(5);
    for case in 0..48 {
        let n = 3 + case % 4;
        let r = ring(n);
        let k = 2 + case % 3;
        let fs: Vec<SPoly> = (0..k)
            .map(|_| {
                let e = rng.range(1, 3) as usize;
                let mut x0 = vec![0; n];
                x0[0] = e;
                random_sparse(&r, &mut rng, 4, 3)
                    .add(&SPoly::from_terms(&r, [(x0, Coef::Int(1.into()))]))
            })
            .collect();
        let f = product(&fs).to_dense();
        let wang = factor_with(HenselLifting::Wang, &f, n - 1);
        let sparse = factor_with(HenselLifting::Sparse, &f, n - 1);
        assert_eq!(sparse, wang, "case {case}");
    }
    let s = take_stats();
    assert!(s.fallback == 0 && s.sparse > 0 && s.mdsolver > 0, "{s:?}");
}

#[test]
fn mdp_solvers_agree() {
    // The three solvers of the multivariate diophantine problem agree.
    let mut rng = Xorshift(3);
    for m in [2usize, 3, 4] {
        let ctx = Ctx {
            k: Mersenne61,
            nvars: m,
            bits: 8,
            mask: 0xff,
            bounds: vec![6; m],
            rng: Rng::new(m as u64),
        };
        let mut poly = |nterms: usize, d0: usize, lead: bool| -> Sp<u64> {
            let mut f = Sp::default();
            for _ in 0..nterms {
                let mut e = vec![rng.range(0, d0 as i64 - 1) as usize];
                e.extend((1..m).map(|_| rng.range(0, 2) as usize));
                f.insert(ctx.pack(&e), rng.range(1, 50) as u64);
            }
            if lead {
                let mut e = vec![0; m];
                e[0] = d0;
                f.insert(ctx.pack(&e), 1);
            }
            f
        };
        let fs = vec![poly(4, 2, true), poly(4, 3, true), poly(3, 1, true)];
        let sigma = vec![poly(3, 2, false), poly(3, 3, false), poly(2, 1, false)];
        let mut c = Sp::default();
        for (i, s) in sigma.iter().enumerate() {
            let mut b = s.clone();
            for (l, f) in fs.iter().enumerate() {
                if l != i {
                    b = ctx.mul(&b, f);
                }
            }
            ctx.add_assign(&mut c, &b);
        }
        let a = vec![1u64; m];
        let solver = || MdpSolver::new(&ctx, fs.clone(), m, &a).unwrap();
        assert_eq!(solver().sparse_interpolate(&c, &sigma).unwrap(), sigma);
        assert_eq!(solver().mdsolver(&c).unwrap(), sigma);
        assert_eq!(solver().dense(&c).unwrap(), sigma);
        assert_eq!(solver().solve(&c, &[&fs]).unwrap(), sigma);
        // Adding a monomial free of x0 gives a problem whose unique solution
        // has denominators (resultants of the F in x0): no polynomial
        // solution.
        let mut e = vec![3; m];
        e[0] = 0;
        let mut bad = c.clone();
        ctx.add_assign(&mut bad, &[(ctx.pack(&e), 1u64)].into_iter().collect());
        assert_eq!(solver().mdsolver(&bad), Err(Fail::NoSolution));
    }
}

#[test]
fn field_arithmetic() {
    let k = Mersenne61;
    let a = M61 - 5;
    assert_eq!(k.mul(&a, &k.inv(&a)), 1);
    assert_eq!(k.mul(&(M61 - 1), &(M61 - 1)), 1);
    assert_eq!(k.to_symmetric(&(M61 - 1)), BigInt::from(-1));
    let big = BigPrime::new(nextprime(&(BigInt::from(1) << 70)));
    let x = big.elem(&BigInt::from(-12345));
    assert_eq!(big.to_symmetric(&x), BigInt::from(-12345));
    assert!(big.mul(&x, &big.inv(&x)) == BigInt::from(1));
}
