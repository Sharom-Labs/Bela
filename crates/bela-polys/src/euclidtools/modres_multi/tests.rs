//! The modular resultants against the remainder sequence.

use super::*;
use crate::euclidtools::{dmp_prs_resultant, dup_prs_resultant, dup_resultant};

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
