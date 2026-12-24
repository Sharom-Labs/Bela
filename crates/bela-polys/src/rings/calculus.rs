//! Derivatives, evaluation and substitution of sparse polynomials
//! (`PolyElement.diff`, `evaluate`, `subs`, `compose`).

use std::sync::Arc;

use super::{PolyRing, SPoly};
use crate::domain::Coef;

impl SPoly {
    /// `f.diff(x_i)`.
    pub fn diff_in(&self, i: usize) -> SPoly {
        let k = self.k();
        self.new_like(
            self.terms
                .in_order()
                .filter(|(m, _)| m[i] > 0)
                .map(|(m, c)| {
                    let mut e = m.clone();
                    e[i] -= 1;
                    (e, k.mul(c, &k.from_int(m[i] as i64)))
                })
                // Modulo p the derivative of x**p is 0.
                .filter(|(_, c)| !c.is_zero()),
        )
    }

    /// The ring without generator `i` (with the same domain and order).
    pub fn ring_without(ring: &Arc<PolyRing>, i: usize) -> Arc<PolyRing> {
        let mut syms = ring.symbols.clone();
        syms.remove(i);
        PolyRing::with_order(syms, ring.dom.clone(), ring.order)
    }

    /// `f.evaluate(x_i, a)` in a ring with several generators: a
    /// polynomial of the ring without `x_i`.
    pub fn evaluate_in(&self, i: usize, a: &Coef) -> SPoly {
        let k = self.k();
        let ring = SPoly::ring_without(&self.ring, i);
        let mut p = SPoly::zero(&ring);
        for (m, c) in self.terms.in_order() {
            let mut rest = m.clone();
            let n = rest.remove(i);
            p.iadd_term(rest, k.mul(c, &k.pow(a, n)));
        }
        p
    }

    /// `f.evaluate(x, a)` in a univariate ring: an element of the domain.
    pub fn evaluate_univariate(&self, a: &Coef) -> Coef {
        let k = self.k();
        let mut r = k.zero();
        for (m, c) in self.terms.in_order() {
            r = k.add(&r, &k.mul(c, &k.pow(a, m[0])));
        }
        r
    }

    /// `f.subs(x_i, a)`: `x_i` replaced by the ground element `a`, in the
    /// same ring.
    pub fn subs_in(&self, i: usize, a: &Coef) -> SPoly {
        let k = self.k();
        let mut p = SPoly::zero(&self.ring);
        for (m, c) in self.terms.in_order() {
            let mut m = m.clone();
            let n = std::mem::replace(&mut m[i], 0);
            p.iadd_term(m, k.mul(c, &k.pow(a, n)));
        }
        p
    }

    /// `f.compose([(x_i, g_i), ...])`: the generators replaced by
    /// polynomials of the same ring.
    pub fn compose_many(&self, reps: &[(usize, SPoly)]) -> SPoly {
        let mut poly = SPoly::zero(&self.ring);
        for (m, c) in self.terms.in_order() {
            let mut m = m.clone();
            let mut sub = SPoly::one(&self.ring);
            for (i, g) in reps {
                let n = std::mem::replace(&mut m[*i], 0);
                if n > 0 {
                    sub = sub.mul(&g.pow(n));
                }
            }
            poly = poly.add(&sub.mul_term(&m, c));
        }
        poly
    }
}
