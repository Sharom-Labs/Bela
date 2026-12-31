//! Polynomials of `sympy.polys.specialpolys`: the test polynomials
//! `f_polys()` and `w_polys()` (from Wang's paper), and Fateman's GCD
//! benchmarks.

use std::sync::Arc;

use num_bigint::BigInt;

use crate::domain::Coef;
use crate::rings::{PolyRing, SPoly};

/// `_f_0()` in `ring("x,y,z", ZZ)`.
pub const F_0: (&str, &str) = (
    "xyz",
    "x**2*y*z**2 + 2*x**2*y*z + 3*x**2*y + 2*x**2 + 3*x + 4*y**2*z**2 + 5*y**2*z + 6*y**2 + y*z**2 + 2*y*z + y + 1",
);

/// `_f_1()` in `ring("x,y,z", ZZ)`.
pub const F_1: (&str, &str) = (
    "xyz",
    "x**3*y*z + x**2*y**2*z**2 + x**2*y**2 + 20*x**2*y*z + 30*x**2*y + x**2*z**2 + 10*x**2*z + x*y**3*z + 30*x*y**2*z + 20*x*y**2 + x*y*z**3 + 10*x*y*z**2 + x*y*z + 610*x*y + 20*x*z**2 + 230*x*z + 300*x + y**2*z**2 + 10*y**2*z + 30*y*z**2 + 320*y*z + 200*y + 600*z + 6000",
);

/// `_f_2()` in `ring("x,y,z", ZZ)`.
pub const F_2: (&str, &str) = (
    "xyz",
    "x**5*y**3 + x**5*y**2*z + x**5*y*z**2 + x**5*z**3 + x**3*y**2 + x**3*y*z + 90*x**3*y + 90*x**3*z + x**2*y**2*z - 11*x**2*y**2 + x**2*z**3 - 11*x**2*z**2 + y*z - 11*y + 90*z - 990",
);

/// `_f_3()` in `ring("x,y,z", ZZ)`.
pub const F_3: (&str, &str) = (
    "xyz",
    "x**5*y**2 + x**4*z**4 + x**4 + x**3*y**3*z + x**3*z + x**2*y**4 + x**2*y**3*z**3 + x**2*y*z**5 + x**2*y*z + x*y**2*z**4 + x*y**2 + x*y*z**7 + x*y*z**3 + x*y*z**2 + y**2*z + y*z**4",
);

/// `_f_4()` in `ring("x,y,z", ZZ)`.
pub const F_4: (&str, &str) = (
    "xyz",
    "-x**9*y**8*z - x**8*y**5*z**3 - x**7*y**12*z**2 - 5*x**7*y**8 - x**6*y**9*z**4 + x**6*y**7*z**3 + 3*x**6*y**7*z - 5*x**6*y**5*z**2 - x**6*y**4*z**3 + x**5*y**4*z**5 + 3*x**5*y**4*z**3 - x**5*y*z**5 + x**4*y**11*z**4 + 3*x**4*y**11*z**2 - x**4*y**8*z**4 + 5*x**4*y**7*z**2 + 15*x**4*y**7 - 5*x**4*y**4*z**2 + x**3*y**8*z**6 + 3*x**3*y**8*z**4 - x**3*y**5*z**6 + 5*x**3*y**4*z**4 + 15*x**3*y**4*z**2 + x**3*y**3*z**5 + 3*x**3*y**3*z**3 - 5*x**3*y*z**4 + x**2*z**7 + 3*x**2*z**5 + x*y**7*z**6 + 3*x*y**7*z**4 + 5*x*y**3*z**4 + 15*x*y**3*z**2 + y**4*z**8 + 3*y**4*z**6 + 5*z**6 + 15*z**4",
);

/// `_f_5()` in `ring("x,y,z", ZZ)`.
pub const F_5: (&str, &str) = (
    "xyz",
    "-x**3 - 3*x**2*y + 3*x**2*z - 3*x*y**2 + 6*x*y*z - 3*x*z**2 - y**3 + 3*y**2*z - 3*y*z**2 + z**3",
);

/// `_f_6()` in `ring("x,y,z,t", ZZ)`.
pub const F_6: (&str, &str) = (
    "xyzt",
    "2115*x**4*y + 45*x**3*z**3*t**2 - 45*x**3*t**2 - 423*x*y**4 - 47*x*y**3 + 141*x*y*z**3 + 94*x*y*z*t - 9*y**3*z**3*t**2 + 9*y**3*t**2 - y**2*z**3*t**2 + y**2*t**2 + 3*z**6*t**2 + 2*z**4*t**3 - 3*z**3*t**2 - 2*z*t**3",
);

/// `_w_1()` in `ring("x,y,z", ZZ)`.
pub const W_1: (&str, &str) = (
    "xyz",
    "4*x**6*y**4*z**2 + 4*x**6*y**3*z**3 - 4*x**6*y**2*z**4 - 4*x**6*y*z**5 + x**5*y**4*z**3 + 12*x**5*y**3*z - x**5*y**2*z**5 + 12*x**5*y**2*z**2 - 12*x**5*y*z**3 - 12*x**5*z**4 + 8*x**4*y**4 + 6*x**4*y**3*z**2 + 8*x**4*y**3*z - 4*x**4*y**2*z**4 + 4*x**4*y**2*z**3 - 8*x**4*y**2*z**2 - 4*x**4*y*z**5 - 2*x**4*y*z**4 - 8*x**4*y*z**3 + 2*x**3*y**4*z + x**3*y**3*z**3 - x**3*y**2*z**5 - 2*x**3*y**2*z**3 + 9*x**3*y**2*z - 12*x**3*y*z**3 + 12*x**3*y*z**2 - 12*x**3*z**4 + 3*x**3*z**3 + 6*x**2*y**3 - 6*x**2*y**2*z**2 + 8*x**2*y**2*z - 2*x**2*y*z**4 - 8*x**2*y*z**3 + 2*x**2*y*z**2 + 2*x*y**3*z - 2*x*y**2*z**3 - 3*x*y*z + 3*x*z**3 - 2*y**2 + 2*y*z**2",
);

/// `_w_2()` in `ring("x,y", ZZ)`.
pub const W_2: (&str, &str) = (
    "xy",
    "24*x**8*y**3 + 48*x**8*y**2 + 24*x**7*y**5 - 72*x**7*y**2 + 25*x**6*y**4 + 2*x**6*y**3 + 4*x**6*y + 8*x**6 + x**5*y**6 + x**5*y**3 - 12*x**5 + x**4*y**5 - x**4*y**4 - 2*x**4*y**3 + 292*x**4*y**2 - x**3*y**6 + 3*x**3*y**3 - x**2*y**5 + 12*x**2*y**3 + 48*x**2 - 12*y**3",
);

/// The `f_polys()` and `w_polys()` data: each polynomial's generator
/// letters and its terms.
pub const F_POLYS: [(&str, &str); 7] = [F_0, F_1, F_2, F_3, F_4, F_5, F_6];
pub const W_POLYS: [(&str, &str); 2] = [W_1, W_2];

/// A polynomial given as a sum of terms `c*x**a*y**b` in the ring of the
/// generators named by `letters` (one letter each).
pub fn parse(ring: &Arc<PolyRing>, letters: &str, src: &str) -> SPoly {
    let mut terms = vec![];
    let mut sign = 1i64;
    for tok in src.split_whitespace() {
        match tok {
            "+" => sign = 1,
            "-" => sign = -1,
            t => {
                let (t, neg) = match t.strip_prefix('-') {
                    Some(t) => (t, true),
                    None => (t, false),
                };
                let mut c = BigInt::from(if neg { -sign } else { sign });
                let mut m = vec![0usize; ring.ngens()];
                for f in t
                    .split('*')
                    .filter(|f| !f.is_empty())
                    .collect::<Vec<_>>()
                    .chunk_by(|_, b| b.parse::<usize>().is_ok())
                {
                    match f {
                        [n] if n.parse::<BigInt>().is_ok() => c *= n.parse::<BigInt>().unwrap(),
                        [g] => m[letters.find(g).expect("a generator")] += 1,
                        [g, e] => {
                            m[letters.find(g).expect("a generator")] += e.parse::<usize>().unwrap()
                        }
                        _ => unreachable!("a term {t}"),
                    }
                }
                terms.push((m, Coef::Int(c)));
                sign = 1;
            }
        }
    }
    SPoly::from_terms(ring, terms)
}

fn sum(ring: &Arc<PolyRing>, ps: impl IntoIterator<Item = SPoly>) -> SPoly {
    ps.into_iter().fold(SPoly::zero(ring), |a, p| a.add(&p))
}

fn konst(ring: &Arc<PolyRing>, n: i64) -> SPoly {
    SPoly::ground(ring, ring.dom.from_int(n))
}

/// `fateman_poly_F_1(n)` in the ring's generators `y_0, ..., y_n`:
/// `(F, G, H)` with a trivial gcd.
pub fn fateman_f1(ring: &Arc<PolyRing>) -> (SPoly, SPoly, SPoly) {
    let y = |i: usize| SPoly::generator(ring, i);
    let n = ring.ngens();
    let u = sum(ring, (0..n).map(y));
    let v = sum(ring, (0..n).map(|i| y(i).pow(2)));
    let f = u.add(&konst(ring, 1)).mul(&u.add(&konst(ring, 2)));
    let w = konst(ring, -3)
        .mul(&y(1))
        .mul(&y(0).pow(2))
        .add(&y(1).pow(2))
        .sub(&konst(ring, 1));
    let g = v.add(&konst(ring, 1)).mul(&w);
    (f, g, SPoly::one(ring))
}

/// `fateman_poly_F_2(n)`: linearly dense quartic inputs.
pub fn fateman_f2(ring: &Arc<PolyRing>) -> (SPoly, SPoly, SPoly) {
    let y = |i: usize| SPoly::generator(ring, i);
    let n = ring.ngens();
    let u = sum(ring, (1..n).map(y));
    let h = y(0).add(&u).add(&konst(ring, 1)).pow(2);
    let f = y(0).sub(&u).sub(&konst(ring, 2)).pow(2);
    let g = y(0).add(&u).add(&konst(ring, 2)).pow(2);
    (h.mul(&f), h.mul(&g), h)
}

/// `fateman_poly_F_3(n)`: sparse inputs (`deg f ~ vars f`).
pub fn fateman_f3(ring: &Arc<PolyRing>) -> (SPoly, SPoly, SPoly) {
    let n = ring.ngens();
    let y = |i: usize| SPoly::generator(ring, i).pow(n);
    let u = sum(ring, (1..n).map(y));
    let h = y(0).add(&u).add(&konst(ring, 1)).pow(2);
    let f = y(0).sub(&u).sub(&konst(ring, 2)).pow(2);
    let g = y(0).add(&u).add(&konst(ring, 2)).pow(2);
    (h.mul(&f), h.mul(&g), h)
}

/// The Swinnerton-Dyer polynomial of order `n >= 1` over `ZZ`: the monic
/// polynomial whose roots are `±√2 ± √3 ± ... ± √p_n` (the first `n`
/// primes). Each prime `p` takes `f(x)` to `f(x - √p) f(x + √p)`: with
/// `f(x - y) = A(x, y²) + y B(x, y²)` (Taylor's expansion), that is
/// `A(x, p)² - p B(x, p)²`.
pub fn swinnerton_dyer(n: usize) -> Vec<Coef> {
    use crate::densearith as da;
    use crate::densetools as dt;
    use crate::domain::Dom;

    let k = &Dom::ZZ;
    let mut f = vec![Coef::Int(1.into()), Coef::Int(0.into())];
    let mut p: u64 = 1;
    for _ in 0..n {
        p = next_prime(p);
        let (mut a, mut b) = (vec![], vec![]);
        let (mut fact, mut pk) = (BigInt::from(1), BigInt::from(1));
        for d in 0..=f.len() {
            if d > 0 {
                fact *= d;
            }
            let t = dt::dup_diff(&f, d, k);
            if t.is_empty() {
                break;
            }
            // f^(d)/d! has integer coefficients.
            let quotient = da::dup_exquo_ground(&t, &Coef::Int(fact.clone()), k);
            let t = crate::domain::or_stopped(quotient, || t);
            // f(x - y) has the term (-y)^d f^(d)(x)/d!; y^d = p^(d/2) or
            // y p^((d-1)/2).
            let sign = if d % 2 == 0 { 1 } else { -1 };
            let t = da::dup_mul_ground(&t, &Coef::Int(&pk * sign), k);
            if d % 2 == 0 {
                a = da::dup_add(&a, &t, k);
            } else {
                b = da::dup_add(&b, &t, k);
                pk *= p;
            }
        }
        let pb2 = da::dup_mul_ground(&da::dup_sqr(&b, k), &Coef::Int(p.into()), k);
        f = da::dup_sub(&da::dup_sqr(&a, k), &pb2, k);
    }
    f
}

/// The least prime greater than `p`.
fn next_prime(p: u64) -> u64 {
    let is_prime = |n: u64| n >= 2 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0);
    (p + 1..)
        .find(|&n| is_prime(n))
        .expect("there are infinitely many primes")
}
