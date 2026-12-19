//! `PolyElement.__pow__` and `square` as SymPy computes them, for inexact
//! domains, where the algorithm and the dict order decide how sums round.
//! (Over exact domains every algorithm gives the same product.)

use num_bigint::BigInt;

use super::{BigMonom, BigPoly};
use num_traits::Zero as _;

fn mono_mul(a: &BigMonom, b: &BigMonom) -> BigMonom {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

impl BigPoly {
    /// `PolyElement.__pow__(n)` for `n >= 0`.
    pub(super) fn pow_ordered(&self, n: usize) -> BigPoly {
        let ring = &self.ring;
        let k = &ring.dom;
        if n == 0 {
            // SymPy raises for `0**0`; `checked_pow` reports that.
            return BigPoly::one(ring);
        }
        if self.terms.len() == 1 {
            let (m, c) = self.terms.in_order().next().expect("one term");
            let m: BigMonom = m.iter().map(|e| e * n).collect();
            let c = if k.is_one(c) { c.clone() } else { k.pow(c, n) };
            return self.new_like([(m, c)]);
        }
        match n {
            1 => self.clone(),
            2 => self.square_ordered(),
            3 => self.mul(&self.square_ordered()),
            _ if self.terms.len() <= 5 => self.pow_multinomial(n),
            _ => self.pow_generic(n),
        }
    }

    /// `_pow_generic`: binary powering by `square`.
    fn pow_generic(&self, mut n: usize) -> BigPoly {
        let mut p = BigPoly::one(&self.ring);
        let mut c = self.clone();
        loop {
            if n & 1 == 1 {
                p = p.mul(&c);
                n -= 1;
                if n == 0 {
                    break;
                }
            }
            c = c.square_ordered();
            n /= 2;
        }
        p
    }

    /// `_pow_multinomial`: sum the multinomial expansion term by term.
    fn pow_multinomial(&self, n: usize) -> BigPoly {
        let k = &self.ring.dom;
        let terms: Vec<(&BigMonom, &crate::domain::Coef)> = self.terms.in_order().collect();
        let mut poly = BigPoly::zero(&self.ring);
        for (exps, mc) in
            bela_ntheory::multinomial::multinomial_coefficients(terms.len(), n as u64)
        {
            let mut monom = vec![BigInt::zero(); self.ring.ngens()];
            // `product_coeff` starts as the Python int `multinomial_coeff`.
            let mut coeff: Result<crate::domain::Coef, BigInt> = Err(mc);
            for (&e, (m, c)) in exps.iter().zip(&terms) {
                if e == 0 {
                    continue;
                }
                let e = e as usize;
                for (a, b) in monom.iter_mut().zip(m.iter()) {
                    *a += b * e;
                }
                let ce = k.pow(c, e);
                coeff = Ok(match coeff {
                    Err(int) => k.mul_int(&ce, &int),
                    Ok(acc) => k.mul(&acc, &ce),
                });
            }
            let coeff = match coeff {
                Ok(c) => c,
                Err(int) => k.from_int(int),
            };
            poly.terms.iadd(k, monom, coeff);
        }
        poly
    }

    /// `f.square()`.
    pub fn square(&self) -> BigPoly {
        if self.terms.tracks_order() {
            self.square_ordered()
        } else {
            self.mul(self)
        }
    }

    /// `PolyElement.square`: cross terms in key order, doubled, then the
    /// squares.
    fn square_ordered(&self) -> BigPoly {
        let k = &self.ring.dom;
        let keys: Vec<(&BigMonom, &crate::domain::Coef)> = self.terms.in_order().collect();
        let mut p = BigPoly::zero(&self.ring);
        for (i, (k1, c1)) in keys.iter().enumerate() {
            for (k2, c2) in &keys[..i] {
                p.terms.accumulate(k, mono_mul(k1, k2), k.mul(c1, c2));
            }
        }
        // `p.imul_num(2)`.
        let two = BigInt::from(2);
        for c in p.terms.values_mut() {
            *c = k.mul_int(c, &two);
        }
        for (m, c) in &keys {
            p.terms.accumulate(k, mono_mul(m, m), k.pow(c, 2));
        }
        p.terms.retain(|_, c| !c.is_zero());
        p
    }
}
