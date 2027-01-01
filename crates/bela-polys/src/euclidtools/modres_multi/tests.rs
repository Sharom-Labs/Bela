//! The modular resultants against the remainder sequence.

use super::*;
use crate::densearith::{dmp_mul, dmp_sub};
use crate::euclidtools::{dmp_prs_resultant, dmp_resultant, dup_prs_resultant, dup_resultant};

struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(0x5851_f42d_4c95_7f2d)
            .wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) % n
    }

    fn coefficient(&mut self, k: &Dom) -> Coef {
        let sign = if self.below(2) == 0 { 1 } else { -1 };
        let size = if self.below(6) == 0 { 1 << 40 } else { 9 };
        let c = BigInt::from(sign * (1 + self.below(size) as i64));
        match k {
            Dom::ZZ => Coef::Int(c),
            _ => Coef::Rat(BigRational::new(c, (1 + self.below(6)).into())),
        }
    }

    /// Of degree `n` in the first variable.
    fn polynomial(&mut self, n: usize, others: usize, k: &Dom) -> Dmp {
        let mut terms = std::collections::BTreeMap::new();
        for i in 0..5 {
            let mut monom: Vec<usize> = vec![if i == 0 {
                n
            } else {
                self.below(n as u64) as usize
            }];
            // The leading coefficient vanishes at some of the points.
            monom.extend((0..others).map(|_| self.below(3) as usize));
            terms.insert(monom.clone(), self.coefficient(k));
            monom[1] = 0;
            terms.insert(monom, self.coefficient(k));
        }
        dmp_from_dict(&terms.into_iter().collect::<Vec<_>>(), others, k)
    }
}

#[test]
fn resultants_are_those_of_the_remainder_sequence() {
    let mut random = Random(3);
    let mut compared = 0;
    for k in [Dom::ZZ, Dom::QQ] {
        for round in 0..60 {
            let others = 1 + round % 2;
            let (n, m) = [(3, 3), (2, 5), (5, 3), (3, 4)][round % 4];
            let f = random.polynomial(n, others, &k);
            let g = if round % 10 == 0 {
                f.clone()
            } else {
                random.polynomial(m, others, &k)
            };
            let new = resultant(&f, &g, others, &k)
                .unwrap()
                .expect("small enough");
            assert_eq!(new, dmp_prs_resultant(&f, &g, others, &k).unwrap().0);
            compared += 1;
        }
    }
    assert_eq!(compared, 120);
}

#[test]
fn rational_resultants_in_one_variable() {
    let mut random = Random(4);
    let k = Dom::QQ;
    for round in 0..60 {
        let mut new = |n: usize| -> Vec<Coef> { (0..n).map(|_| random.coefficient(&k)).collect() };
        let (f, g) = (new(1 + round % 7), new(1 + round % 5));
        let expected = dup_prs_resultant(&f, &g, &k).unwrap().0;
        assert_eq!(dup_resultant(&f, &g, &k).unwrap(), expected);
    }
}

/// A polynomial in `u + 1` variables over `ZZ` from its terms.
fn integral(terms: &[(&[usize], i64)], u: usize) -> Dmp {
    let mut terms: Vec<_> = terms
        .iter()
        .map(|(m, c)| (m.to_vec(), Coef::Int(BigInt::from(*c))))
        .collect();
    terms.sort_by(|a, b| a.0.cmp(&b.0));
    dmp_from_dict(&terms, u, &Dom::ZZ)
}

#[test]
fn sparse_polynomials_are_left_to_the_remainder_sequence() {
    let k = Dom::ZZ;
    let pair = |n: usize| {
        let f = integral(&[(&[3, 0], 1), (&[0, n], 1), (&[0, 0], 1)], 1);
        let g = integral(&[(&[3, 0], 1), (&[1, 0], 1), (&[0, n / 2], 1)], 1);
        (f, g)
    };
    let (f, g) = pair(20_000);
    assert!(resultant(&f, &g, 1, &k).unwrap().is_none());
    // For f = x**3 + a and g = x**3 + x + b it is (b - a)**3 - a.
    let (f, g) = pair(2000);
    let (new, used) = bela_par::work::limited(1_000_000, || dmp_resultant(&f, &g, 1, &k));
    assert!(used.is_some());
    let a = integral(&[(&[2000], 1), (&[0], 1)], 0);
    let c = integral(&[(&[2000], -1), (&[1000], 1), (&[0], -1)], 0);
    let cube = dmp_mul(&c, &dmp_mul(&c, &c, 0, &k), 0, &k);
    assert_eq!(new.unwrap(), dmp_sub(&cube, &a, 0, &k));

    // For f and f + c it is c**8.
    let f = integral(&[(&[8, 0, 0], 1), (&[0, 40, 0], 1), (&[0, 0, 0], 1)], 2);
    let g = integral(
        &[
            (&[8, 0, 0], 1),
            (&[0, 40, 0], 1),
            (&[0, 0, 40], 1),
            (&[0, 0, 0], 2),
        ],
        2,
    );
    assert!(resultant(&f, &g, 2, &k).unwrap().is_none());
    let (new, used) = bela_par::work::limited(1_000_000, || dmp_resultant(&f, &g, 2, &k));
    assert!(used.is_some());
    let mut power = integral(&[(&[0, 40], 1), (&[0, 0], 1)], 1);
    for _ in 0..3 {
        power = dmp_mul(&power, &power, 1, &k);
    }
    assert_eq!(new.unwrap(), power);
}

#[test]
fn a_limit_ends_a_resultant() {
    let mut random = Random(6);
    let k = Dom::ZZ;
    let (f, g) = (random.polynomial(4, 2, &k), random.polynomial(4, 2, &k));
    let (result, used) = bela_par::work::limited(50, || resultant(&f, &g, 2, &k));
    assert!(result.is_err() && used.is_none());
}

#[test]
fn leading_coefficients_may_vanish_modulo_a_prime() {
    let k = Dom::ZZ;
    let p = Primes::new().next().unwrap() as i64;
    assert_eq!(p, 2_147_483_647);
    let plain = integral(&[(&[3, 0], 2), (&[1, 1], 1), (&[0, 0], 5)], 1);
    let one = integral(&[(&[3, 0], p), (&[2, 1], 3), (&[0, 1], 1), (&[0, 0], 1)], 1);
    let two = integral(&[(&[3, 1], p), (&[2, 0], p), (&[1, 1], 1), (&[0, 0], 7)], 1);
    let all = [plain, one, two];
    for f in &all {
        for g in &all {
            let new = resultant(f, g, 1, &k).unwrap().expect("small enough");
            assert_eq!(new, dmp_prs_resultant(f, g, 1, &k).unwrap().0);
        }
    }
}
