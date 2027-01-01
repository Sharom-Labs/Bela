//! Groebner bases of sparse polynomials (`sympy/polys/groebnertools.py`
//! and `fglmtools.py`): Buchberger's algorithm, the F5B algorithm, the
//! basis checks, lcm and gcd through bases, and FGLM's change of order.
//!
//! The polynomials are elements of one ring, whose order is the monomial
//! order. A reduced Groebner basis is unique for its order, so the order
//! in which the algorithms visit pairs (SymPy's set iteration) doesn't
//! change any result.

mod buchberger;
pub mod f5b;
mod fglm;
mod lcm;
mod normal;

use std::sync::Arc;

use crate::domain::{Coef, PResult, PolyError};
use crate::rings::{Monom, PolyRing, SPoly};

pub(crate) use buchberger::Completion;
pub use buchberger::buchberger;
pub use f5b::f5b;
pub use fglm::{matrix_fglm, representing_matrices};
pub use lcm::{groebner_gcd, groebner_lcm};

/// A Groebner basis algorithm (`polyconfig`'s `groebner` option).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Buchberger,
    F5B,
}

impl Method {
    /// The method named `name`, or SymPy's `ValueError`.
    pub fn from_name(name: &str) -> PResult<Method> {
        match name {
            "buchberger" => Ok(Method::Buchberger),
            "f5b" => Ok(Method::F5B),
            _ => Err(PolyError::Value(format!(
                "'{name}' is not a valid Groebner bases algorithm (valid are 'buchberger' and 'f5b')"
            ))),
        }
    }
}

/// `groebner(seq, ring, method)`: the reduced Groebner basis. Over a ring
/// the basis is computed in its field and the denominators are cleared.
pub fn groebner(seq: &[SPoly], ring: &Arc<PolyRing>, method: Method) -> PResult<Vec<SPoly>> {
    let dom = &ring.dom;
    let (work, orig) = if !dom.is_field() || !dom.has_assoc_field() {
        if !dom.has_assoc_field() {
            return Err(PolyError::Domain(format!(
                "Cannot compute a Groebner basis over {}",
                dom.name()
            )));
        }
        let field = PolyRing::with_order(ring.symbols.clone(), dom.get_field(), ring.order);
        (field, Some(ring))
    } else {
        (ring.clone(), None)
    };
    let mut seq = seq
        .iter()
        .map(|s| s.set_ring(&work))
        .collect::<PResult<Vec<_>>>()?;
    // Zero generators have no leading monomial and do not affect the ideal.
    seq.retain(|p| !p.is_zero());
    // The reduced basis is the same for each algorithm. A single
    // polynomial is its own basis.
    let f4 = match seq.len() {
        0 | 1 => None,
        _ => crate::f4::groebner_in(&work, &seq)?,
    };
    let g = match (f4, method) {
        (Some(g), _) => g,
        (None, Method::Buchberger) => buchberger(&seq, &work)?,
        (None, Method::F5B) => f5b(&seq, &work)?,
    };
    match orig {
        None => Ok(g),
        Some(orig) => g
            .iter()
            .map(|p| p.clear_denoms().1.set_ring(orig))
            .collect(),
    }
}

/// The leading monomials' order key.
pub(crate) fn key(ring: &PolyRing, m: &[usize]) -> Vec<i64> {
    ring.order.key(m)
}

/// `monomial_lcm(a, b)`.
pub fn monomial_lcm(a: &[usize], b: &[usize]) -> Monom {
    a.iter().zip(b).map(|(x, y)| *x.max(y)).collect()
}

/// `monomial_div(a, b)`: `a / b`, or `None`.
pub fn monomial_div(a: &[usize], b: &[usize]) -> Option<Monom> {
    a.iter().zip(b).map(|(x, y)| x.checked_sub(*y)).collect()
}

/// `monomial_mul(a, b)`.
pub fn monomial_mul(a: &[usize], b: &[usize]) -> Monom {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// `monomial_divides(a, b)`: whether `a` divides `b`.
pub fn monomial_divides(a: &[usize], b: &[usize]) -> bool {
    a.iter().zip(b).all(|(x, y)| x <= y)
}

/// `term_div(a, b, K)` over a field: `a / b`, or `None` when the monomials
/// don't divide.
pub fn term_div(
    ring: &PolyRing,
    a: &(Monom, Coef),
    b: &(Monom, Coef),
) -> PResult<Option<(Monom, Coef)>> {
    let Some(m) = monomial_div(&a.0, &b.0) else {
        return Ok(None);
    };
    let k = &ring.dom;
    if !k.is_field() && !k.rem(&a.1, &b.1)?.is_zero() {
        return Ok(None);
    }
    Ok(Some((m, k.quo(&a.1, &b.1)?)))
}

/// `spoly(p1, p2, ring)`: the S-polynomial of monic `p1` and `p2`.
pub fn spoly(p1: &SPoly, p2: &SPoly) -> SPoly {
    let (lm1, lm2) = (p1.lm(), p2.lm());
    let lcm = monomial_lcm(&lm1, &lm2);
    let m1 = monomial_div(&lcm, &lm1).expect("the lcm is a multiple");
    let m2 = monomial_div(&lcm, &lm2).expect("the lcm is a multiple");
    p1.mul_monom(&m1).sub(&p2.mul_monom(&m2))
}

/// `red_groebner(G, ring)`: a reduced basis from a Groebner basis, from a
/// subset of its generators that generates the ideal.
pub fn red_groebner(g: &[SPoly]) -> PResult<Vec<SPoly>> {
    let mut f: Vec<SPoly> = g.to_vec();
    let mut h: Vec<SPoly> = vec![];
    while let Some(f0) = f.pop() {
        let lm0 = f0.lm();
        if !f.iter().chain(&h).any(|p| monomial_divides(&p.lm(), &lm0)) {
            h.push(f0);
        }
    }
    let mut q = vec![];
    for (i, p) in h.iter().enumerate() {
        let others: Vec<SPoly> = h[..i].iter().chain(&h[i + 1..]).cloned().collect();
        let r = p.rem_many(&others)?;
        if !r.is_zero() {
            q.push(r);
        }
    }
    q.iter().map(SPoly::monic).collect()
}

/// `is_groebner(G, ring)`.
pub fn is_groebner(g: &[SPoly]) -> PResult<bool> {
    for i in 0..g.len() {
        for j in i + 1..g.len() {
            if !spoly(&g[i], &g[j]).rem_many(g)?.is_zero() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// `G` sorted by increasing leading monomial (`is_minimal` and
/// `is_reduced` sort their argument in place).
pub fn sort_by_lm(g: &mut [SPoly]) {
    g.sort_by_key(|p| key(&p.ring, &p.lm()));
}

/// `is_minimal(G, ring)`: monic, and no leading monomial divides another.
pub fn is_minimal(g: &mut [SPoly]) -> bool {
    sort_by_lm(g);
    for (i, p) in g.iter().enumerate() {
        if !p.k().is_one(&p.lc()) {
            return false;
        }
        let lm = p.lm();
        if g.iter()
            .enumerate()
            .any(|(j, h)| j != i && monomial_divides(&h.lm(), &lm))
        {
            return false;
        }
    }
    true
}

/// `is_reduced(G, ring)`: monic, and no leading monomial divides another
/// basis element's term.
pub fn is_reduced(g: &mut [SPoly]) -> bool {
    sort_by_lm(g);
    for (i, p) in g.iter().enumerate() {
        if !p.k().is_one(&p.lc()) {
            return false;
        }
        for m in p.terms.keys() {
            if g.iter()
                .enumerate()
                .any(|(j, h)| j != i && monomial_divides(&h.lm(), m))
            {
                return false;
            }
        }
    }
    true
}

/// The basis's polynomials sorted by decreasing leading monomial.
pub(crate) fn sort_desc(g: &mut [SPoly]) {
    g.sort_by_key(|p| std::cmp::Reverse(key(&p.ring, &p.lm())));
}
