//! A polynomial's terms, degrees and leading parts (`PolyElement.terms`,
//! `degree`, `tail_degrees`, `coeff`, ...).

use super::{Monom, MonomialOrder, SPoly};
use crate::domain::Coef;

impl SPoly {
    /// `f.terms(order)`: the terms by decreasing monomial under `order`.
    pub fn sorted_terms(&self, order: MonomialOrder) -> Vec<(Monom, Coef)> {
        let mut t: Vec<(Monom, Coef)> = self
            .terms
            .iter()
            .rev()
            .map(|(m, c)| (m.clone(), c.clone()))
            .collect();
        if order != MonomialOrder::Lex {
            t.sort_by(|a, b| order.cmp(&b.0, &a.0));
        }
        t
    }

    /// `f.terms()` under the ring's order.
    pub fn ordered_terms(&self) -> Vec<(Monom, Coef)> {
        self.sorted_terms(self.ring.order)
    }

    /// `f.degree(x_i)`: `None` for the zero polynomial (SymPy's `-oo`).
    pub fn degree_in(&self, i: usize) -> Option<usize> {
        self.terms.keys().map(|m| m[i]).max()
    }

    /// `f.tail_degree(x_i)`.
    pub fn tail_degree_in(&self, i: usize) -> Option<usize> {
        self.terms.keys().map(|m| m[i]).min()
    }

    /// `f.degrees()`: `None` for zero.
    pub fn degrees(&self) -> Option<Vec<usize>> {
        (!self.is_zero()).then(|| {
            (0..self.ring.ngens())
                .map(|i| self.degree_in(i).unwrap())
                .collect()
        })
    }

    /// `f.tail_degrees()`.
    pub fn tail_degrees(&self) -> Option<Vec<usize>> {
        (!self.is_zero()).then(|| {
            (0..self.ring.ngens())
                .map(|i| self.tail_degree_in(i).unwrap())
                .collect()
        })
    }

    /// `f._get_coeff(m)`.
    pub fn coeff_of(&self, m: &[usize]) -> Coef {
        self.terms
            .get(m)
            .cloned()
            .unwrap_or_else(|| self.k().zero())
    }

    /// `f.LM`: the leading monomial, the zero monomial for zero.
    pub fn lm(&self) -> Monom {
        self.leading_expv()
            .cloned()
            .unwrap_or_else(|| self.ring.zero_monom())
    }

    /// `f.leading_monom()`: the leading monomial with coefficient one
    /// (zero for zero, or in a ring without generators).
    pub fn leading_monom_poly(&self) -> SPoly {
        let mut p = SPoly::zero(&self.ring);
        if let Some(m) = self.leading_expv() {
            if !m.is_empty() {
                p.terms.insert(m.clone(), self.k().one());
            }
        }
        p
    }

    /// `f.leading_term()` as a polynomial.
    pub fn leading_term_poly(&self) -> SPoly {
        let mut p = SPoly::zero(&self.ring);
        if let Some((m, c)) = self.leading_term() {
            p.terms.insert(m.clone(), c.clone());
        }
        p
    }

    /// `f.is_generator`.
    pub fn is_generator(&self) -> bool {
        self.terms.len() == 1
            && self
                .terms
                .iter()
                .all(|(m, c)| self.k().is_one(c) && m.iter().sum::<usize>() == 1)
    }

    /// `f.is_monomial`.
    pub fn is_monomial(&self) -> bool {
        self.is_zero() || (self.terms.len() == 1 && self.k().is_one(&self.lc()))
    }

    /// `f.is_linear`.
    pub fn is_linear(&self) -> bool {
        self.terms.keys().all(|m| m.iter().sum::<usize>() <= 1)
    }

    /// `f.is_quadratic`.
    pub fn is_quadratic(&self) -> bool {
        self.terms.keys().all(|m| m.iter().sum::<usize>() <= 2)
    }

    /// `f.l1_norm()`.
    pub fn l1_norm(&self) -> Coef {
        let k = self.k();
        self.terms
            .in_order()
            .fold(k.zero(), |acc, (_, c)| k.add(&acc, &k.abs(c)))
    }

    /// `f.mul_monom(m)`.
    pub fn mul_monom(&self, m: &[usize]) -> SPoly {
        self.new_like(
            self.terms
                .in_order()
                .map(|(fm, c)| (super::mono_mul(fm, m), c.clone())),
        )
    }

    /// `f.mul_term((m, c))`.
    pub fn mul_term(&self, m: &[usize], c: &Coef) -> SPoly {
        if self.is_zero() || c.is_zero() {
            return SPoly::zero(&self.ring);
        }
        if m.iter().all(|&e| e == 0) {
            return self.mul_ground(c);
        }
        let k = self.k();
        self.new_like(
            self.terms
                .in_order()
                .map(|(fm, fc)| (super::mono_mul(fm, m), k.mul(fc, c))),
        )
    }
}
