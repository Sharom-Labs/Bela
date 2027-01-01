//! The modular gcd over number fields against the remainder sequence.

use super::*;
use crate::densearith::dmp_mul;
use crate::densetools::dmp_ground_monic;
use crate::euclidtools::dmp_ff_prs_gcd;
use crate::ex::{ExElem, ExObj};

/// The name of a field's generator, which nothing here looks into.
#[derive(Debug)]
struct Name(&'static str);

fn field(name: &'static str, modulus: &[i64]) -> Dom {
    let ext = ExElem(Arc::new(Name(name)) as Arc<dyn ExObj>);
    Dom::Alg(Arc::new(crate::anp::AlgDom {
        modulus: modulus
            .iter()
            .map(|c| BigRational::from(BigInt::from(*c)))
            .collect(),
        ext: ext.clone(),
        generator: ext.clone(),
        orig: ext,
        name: name.into(),
    }))
}

impl ExObj for Name {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn eq_dyn(&self, other: &dyn ExObj) -> bool {
        other
            .as_any()
            .downcast_ref::<Name>()
            .is_some_and(|o| o.0 == self.0)
    }
    fn hash_dyn(&self) -> u64 {
        self.0.len() as u64
    }
    fn is_zero(&self) -> bool {
        false
    }
    fn sort_cmp(&self, _: &dyn ExObj) -> std::cmp::Ordering {
        std::cmp::Ordering::Equal
    }
}

fn fields() -> Vec<Dom> {
    vec![
        field("sqrt(2)", &[1, 0, -2]),
        field("3*a**2 = 5", &[3, 0, -5]),
        field("cubic", &[1, 0, 0, -2]),
        // Reducible modulo every prime.
        field("sqrt(2) + sqrt(3)", &[1, 0, -10, 0, 1]),
        Dom::QQ_I,
    ]
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(0x5851_f42d_4c95_7f2d)
            .wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) % n
    }

    fn rational(&mut self) -> BigRational {
        let d = if self.below(4) == 0 {
            1 + self.below(9)
        } else {
            1
        };
        BigRational::new((self.below(19) as i64 - 9).into(), d.into())
    }

    fn polynomial(&mut self, variables: usize, degree: u64, k: &Dom) -> Dmp {
        let n = match k {
            Dom::Alg(field) => field.modulus.len() - 1,
            _ => 2,
        };
        let terms = 1 + self.below(5);
        let mut all = std::collections::BTreeMap::new();
        for _ in 0..terms {
            let monom: Monom = (0..variables)
                .map(|_| self.below(degree + 1) as usize)
                .collect();
            let mut c: Vec<_> = (0..n).map(|_| self.rational()).collect();
            let c = if *k == Dom::QQ_I {
                Coef::GRat(Box::new((c[0].clone(), c[1].clone())))
            } else {
                while c.first().is_some_and(|c| c.is_zero()) {
                    c.remove(0);
                }
                Coef::Alg(Arc::new(c))
            };
            if !c.is_zero() {
                all.insert(monom, c);
            }
        }
        dmp_from_dict(&all.into_iter().collect::<Vec<_>>(), variables - 1, k)
    }
}

#[test]
fn gcds_are_those_of_the_remainder_sequence() {
    let mut random = Random(5);
    let (mut constant, mut others) = (0, 0);
    for k in fields() {
        for round in 0..36 {
            let variables = 1 + round % 3;
            let u = variables - 1;
            let degree = [3, 1, 1][u];
            let mut new = || random.polynomial(variables, degree, &k);
            let (a, b, c, d) = (new(), new(), new(), new());
            // Sometimes with a double factor, or with none in common.
            let c = match round % 6 {
                0 => dmp_mul(&c, &d, u, &k),
                1 => dmp_one(u, &k),
                _ => c,
            };
            let (f, g) = (dmp_mul(&a, &c, u, &k), dmp_mul(&b, &c, u, &k));
            if dmp_zero_p(&f, u) || dmp_zero_p(&g, u) {
                continue;
            }
            let (h, cff, cfg) = cofactors(&f, &g, u, &k).unwrap().expect("small enough");
            let expected = dmp_ff_prs_gcd(&f, &g, u, &k).unwrap();
            assert_eq!((&h, &cff, &cfg), (&expected.0, &expected.1, &expected.2));
            assert_eq!(h, dmp_ground_monic(&h, u, &k).unwrap());
            if h == dmp_one(u, &k) {
                constant += 1;
            } else {
                others += 1;
            }
        }
    }
    assert!(constant >= 20 && others > 60, "{constant} and {others}");
}

#[test]
fn a_ring_knows_its_units() {
    let m = [1, 0, -2].map(|c| BigRational::from(BigInt::from(c)));
    // 3**2 = 2 modulo 7: a - 3 divides zero, and a is a unit.
    let ring = Ring::new(&m, 7).unwrap();
    assert!(ring.inverse(&[4, 1]).is_none());
    let inverse = ring.inverse(&[0, 1]).unwrap();
    assert_eq!(ring.mul(&inverse, &[0, 1]), [1, 0]);
    // a**2 = 2 has a double root modulo 2.
    assert!(Ring::new(&m, 2).is_none());
}

#[test]
fn a_limit_ends_a_gcd() {
    let k = &fields()[2];
    let mut random = Random(1);
    let mut new = || random.polynomial(3, 3, k);
    let (a, b, c) = (new(), new(), new());
    let (f, g) = (dmp_mul(&a, &c, 2, k), dmp_mul(&b, &c, 2, k));
    let (result, used) = bela_par::work::limited(50, || cofactors(&f, &g, 2, k));
    assert!(result.is_err() && used.is_none());
}

/// A polynomial in `x` and `y` from its terms `(i, j, c)` for `c*x**i*y**j`.
fn rational(terms: &[(usize, usize, BigRational)], k: &Dom) -> Dmp {
    let mut terms: Vec<(Monom, Coef)> = terms
        .iter()
        .map(|(i, j, c)| {
            let c = match k {
                Dom::QQ_I => Coef::GRat(Box::new((c.clone(), BigRational::zero()))),
                _ => Coef::Alg(Arc::new(vec![c.clone()])),
            };
            (vec![*i, *j], c)
        })
        .collect();
    terms.sort_by(|a, b| a.0.cmp(&b.0));
    dmp_from_dict(&terms, 1, k)
}

#[test]
fn unlucky_primes_change_no_gcd() {
    let p = Primes::new().next().unwrap() as i64;
    assert_eq!(p, 2_147_483_647);
    let whole = |c: i64| BigRational::from(BigInt::from(c));
    let part = || BigRational::new(BigInt::one(), p.into());
    let mut fields = fields();
    // With a double factor modulo the first prime.
    fields.push(field("sqrt(p)", &[1, 0, -p]));
    // Without its leading term modulo the first prime.
    fields.push(field("p*a**2 = 2", &[p, 0, -2]));
    for k in fields {
        let new = |terms: &[(usize, usize, BigRational)]| rational(terms, &k);
        let sum = new(&[(1, 0, whole(1)), (0, 1, whole(1))]);
        let one = new(&[(1, 0, whole(1)), (0, 0, whole(1))]);
        // (a, b, c) with coprime a and b, and a monic c: the gcd of a*c and b*c.
        let cases = [
            // a and b are equal modulo the first prime.
            (
                one.clone(),
                new(&[(1, 0, whole(1)), (0, 0, whole(1 + p))]),
                sum.clone(),
            ),
            (
                one.clone(),
                new(&[(1, 0, whole(1)), (0, 0, whole(1 + p))]),
                dmp_one(1, &k),
            ),
            // The leading coefficient of a vanishes modulo it.
            (new(&[(1, 0, whole(p)), (0, 0, whole(1))]), one.clone(), sum),
            // The gcd has it in a denominator.
            (
                one,
                new(&[(1, 0, whole(1)), (0, 0, whole(2))]),
                new(&[(1, 0, whole(1)), (0, 1, part())]),
            ),
        ];
        for (a, b, c) in cases {
            let (f, g) = (dmp_mul(&a, &c, 1, &k), dmp_mul(&b, &c, 1, &k));
            let found = cofactors(&f, &g, 1, &k).unwrap().expect("small enough");
            assert_eq!(found, (c, a, b));
        }
    }
}
