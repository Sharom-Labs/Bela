//! Changing a polynomial's generators: `PolyElement.drop`,
//! `drop_to_ground`, and `symmetrize` (in the elementary symmetric
//! polynomials).

use std::sync::Arc;

use super::{PolyRing, SPoly};
use crate::domain::{Coef, Dom, PResult, PolyError};

impl SPoly {
    /// `f.drop(x_i)` with several generators: `f` as a polynomial of the
    /// ring without `x_i`, which it mustn't contain.
    pub fn drop_gen(&self, i: usize) -> PResult<SPoly> {
        let ring = SPoly::ring_without(&self.ring, i);
        let mut p = SPoly::zero(&ring);
        for (m, c) in self.terms.in_order() {
            if m[i] != 0 {
                return Err(PolyError::Value("drop".into()));
            }
            let mut m = m.clone();
            m.remove(i);
            p.terms.insert(m, c.clone());
        }
        Ok(p)
    }

    /// The ring `f.drop_to_ground(x_i)` maps into: the other generators
    /// over `K[x_i]`.
    pub fn ring_to_ground(ring: &Arc<PolyRing>, i: usize) -> Arc<PolyRing> {
        let mut syms = ring.symbols.clone();
        let g = syms.remove(i);
        let inner = PolyRing::with_order(vec![g], ring.dom.clone(), ring.order);
        PolyRing::with_order(syms, Dom::Poly(inner), ring.order)
    }

    /// `f.drop_to_ground(x_i)`.
    pub fn drop_to_ground(&self, i: usize) -> PResult<SPoly> {
        if self.ring.ngens() == 1 {
            return Err(PolyError::Value(
                "Cannot drop only generator to ground".into(),
            ));
        }
        let ring = SPoly::ring_to_ground(&self.ring, i);
        let Dom::Poly(inner) = &ring.dom else {
            unreachable!()
        };
        let k = ring.dom.clone();
        let mut p = SPoly::zero(&ring);
        for (m, c) in self.terms.in_order() {
            let mut rest = m.clone();
            let e = rest.remove(i);
            let t = SPoly::generator(inner, 0).pow(e).mul_ground(c);
            p.iadd_term(rest, k.mul(&Coef::Poly(Arc::new(t)), &k.one()));
        }
        Ok(p)
    }

    /// `f.symmetrize()`: `(symmetric, remainder, n)` with `f` equal to
    /// `symmetric` in the elementary symmetric polynomials `s_1..s_n` (as
    /// the generators) plus `remainder`.
    pub fn symmetrize(&self) -> (SPoly, SPoly) {
        let ring = &self.ring;
        let n = ring.ngens();
        let mut f = self.clone();
        if n == 0 {
            return (f, SPoly::zero(ring));
        }
        let polys: Vec<SPoly> = (1..=n).map(|i| symmetric_poly(ring, i)).collect();
        let mut powers: std::collections::HashMap<(usize, usize), SPoly> = Default::default();
        let mut symmetric = SPoly::zero(ring);
        while !f.is_zero() {
            let mut best: Option<(usize, Vec<usize>, Coef)> = None;
            for (monom, coeff) in f.ordered_terms() {
                if (0..n - 1).all(|i| monom[i] >= monom[i + 1]) {
                    let height = (0..n).map(|j| (n - j) * monom[j]).max().unwrap();
                    if best.as_ref().is_none_or(|b| height as i64 > b.0 as i64) {
                        best = Some((height, monom, coeff));
                    }
                }
            }
            let Some((_, monom, coeff)) = best else {
                break;
            };
            let exps: Vec<usize> = (0..n)
                .map(|j| monom[j] - if j + 1 < n { monom[j + 1] } else { 0 })
                .collect();
            symmetric = symmetric.add(&SPoly::from_terms(ring, [(exps.clone(), coeff.clone())]));
            let mut product = SPoly::ground(ring, coeff);
            for (i, &e) in exps.iter().enumerate() {
                let pw = powers
                    .entry((i, e))
                    .or_insert_with(|| polys[i].pow(e))
                    .clone();
                product = product.mul(&pw);
            }
            f = f.sub(&product);
        }
        (symmetric, f)
    }
}

/// `ring.symmetric_poly(n)`: the elementary symmetric polynomial of degree
/// `n` in the ring's generators.
pub fn symmetric_poly(ring: &Arc<PolyRing>, n: usize) -> SPoly {
    let g = ring.ngens();
    let mut p = SPoly::zero(ring);
    let one = ring.dom.one();
    let mut subset: Vec<usize> = (0..n).collect();
    if n > g {
        return p;
    }
    loop {
        let mut m = vec![0; g];
        for &i in &subset {
            m[i] = 1;
        }
        p.terms.insert(m, one.clone());
        // the next subset in lexicographic order
        let mut j = n;
        loop {
            if j == 0 {
                return p;
            }
            j -= 1;
            if subset[j] < g - n + j {
                break;
            }
        }
        subset[j] += 1;
        for l in j + 1..n {
            subset[l] = subset[l - 1] + 1;
        }
    }
}
