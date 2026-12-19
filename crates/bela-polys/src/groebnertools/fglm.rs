//! `matrix_fglm` (`sympy/polys/fglmtools.py`): the reduced Groebner basis
//! of a zero-dimensional ideal for another monomial order, by linear
//! algebra in the quotient ring (Faugere, Gianni, Lazard and Mora).

use std::sync::Arc;

use super::{monomial_div, monomial_mul, sort_desc};
use crate::domain::{Coef, Dom, PResult};
use crate::orderings::MonomialOrder;
use crate::rings::{Monom, PolyRing, SPoly};

type Matrix = Vec<Vec<Coef>>;

/// `_incr_k(m, k)`: `m` times the `k`-th generator.
fn incr_k(m: &[usize], k: usize) -> Monom {
    let mut m = m.to_vec();
    m[k] += 1;
    m
}

fn matrix_mul(k: &Dom, m: &Matrix, v: &[Coef]) -> Vec<Coef> {
    m.iter()
        .map(|row| {
            row.iter()
                .zip(v)
                .fold(k.zero(), |acc, (a, b)| k.add(&acc, &k.mul(a, b)))
        })
        .collect()
}

/// `_update(s, lambda, P)`: `P` updated so that `P' v = e_s`.
fn update(k: &Dom, s: usize, lambda: &[Coef], mut p: Matrix) -> PResult<Matrix> {
    let kk = (s..lambda.len())
        .find(|&j| !lambda[j].is_zero())
        .expect("v is independent");
    for r in 0..lambda.len() {
        if r != kk {
            let row = (0..p[r].len())
                .map(|j| {
                    Ok(k.sub(
                        &p[r][j],
                        &k.exquo(&k.mul(&p[kk][j], &lambda[r]), &lambda[kk])?,
                    ))
                })
                .collect::<PResult<Vec<_>>>()?;
            p[r] = row;
        }
    }
    p[kk] = p[kk]
        .iter()
        .map(|a| k.exquo(a, &lambda[kk]))
        .collect::<PResult<_>>()?;
    p.swap(kk, s);
    Ok(p)
}

/// `_representing_matrices(basis, G, ring)`: the matrices of `m -> x_i m`
/// in the quotient ring, one for each generator.
pub fn representing_matrices(
    basis: &[Monom],
    g: &[SPoly],
    ring: &Arc<PolyRing>,
) -> PResult<Vec<Matrix>> {
    let k = &ring.dom;
    let n = ring.ngens();
    (0..n)
        .map(|i| {
            let var = incr_k(&ring.zero_monom(), i);
            let mut m = vec![vec![k.zero(); basis.len()]; basis.len()];
            for (col, v) in basis.iter().enumerate() {
                let mut t = SPoly::zero(ring);
                t.terms.insert(monomial_mul(&var, v), k.one());
                let r = t.rem_many(g)?;
                for (monom, coeff) in r.sorted_terms(ring.order) {
                    let row = basis
                        .iter()
                        .position(|b| *b == monom)
                        .expect("the remainder is in the basis's span");
                    m[row][col] = coeff;
                }
            }
            Ok(m)
        })
        .collect()
}

/// `_basis(G, ring)`: the monomials no leading monomial of `G` divides,
/// a basis of the quotient ring, sorted by the ring's order.
fn basis(g: &[SPoly], ring: &Arc<PolyRing>) -> Vec<Monom> {
    let order = ring.order;
    let lms: Vec<Monom> = g.iter().map(SPoly::lm).collect();
    let mut candidates = vec![ring.zero_monom()];
    let mut out: Vec<Monom> = vec![];
    while let Some(t) = candidates.pop() {
        if !out.contains(&t) {
            out.push(t.clone());
        }
        for k in 0..ring.ngens() {
            let m = incr_k(&t, k);
            if lms.iter().all(|lm| monomial_div(&m, lm).is_none()) {
                candidates.push(m);
            }
        }
        candidates.sort_by_key(|m| std::cmp::Reverse(order.key(m)));
    }
    out.sort_by_key(|m| order.key(m));
    out
}

/// `matrix_fglm(F, ring, O_to)`: the reduced basis `F` of a
/// zero-dimensional ideal converted to the order `to`.
pub fn matrix_fglm(f: &[SPoly], ring: &Arc<PolyRing>, to: MonomialOrder) -> PResult<Vec<SPoly>> {
    let k = &ring.dom;
    let n = ring.ngens();
    let ring_to = PolyRing::with_order(ring.symbols.clone(), k.clone(), to);
    let old = basis(f, ring);
    let m = representing_matrices(&old, f, ring)?;
    let mut s: Vec<Monom> = vec![ring.zero_monom()];
    let mut e0 = vec![k.zero(); old.len()];
    e0[0] = k.one();
    let mut v: Vec<Vec<Coef>> = vec![e0];
    let mut g: Vec<SPoly> = vec![];
    let sort = |l: &mut Vec<(usize, usize)>, s: &[Monom]| {
        l.sort_by(|a, b| {
            to.key(&incr_k(&s[b.1], b.0))
                .cmp(&to.key(&incr_k(&s[a.1], a.0)))
        });
    };
    let mut l: Vec<(usize, usize)> = (0..n).map(|i| (i, 0)).collect();
    sort(&mut l, &s);
    let mut t = l.pop().expect("a generator");
    let mut p: Matrix = (0..old.len())
        .map(|i| {
            (0..old.len())
                .map(|j| if i == j { k.one() } else { k.zero() })
                .collect()
        })
        .collect();
    loop {
        let len = s.len();
        let vt = matrix_mul(k, &m[t.0], &v[t.1]);
        let lambda = matrix_mul(k, &p, &vt);
        if lambda[len..].iter().all(Coef::is_zero) {
            // v is a combination of V
            let mut h = SPoly::zero(ring);
            h.terms.insert(incr_k(&s[t.1], t.0), k.one());
            for (i, c) in lambda[..len].iter().enumerate() {
                if !c.is_zero() {
                    h.iadd_term(s[i].clone(), k.neg(c));
                }
            }
            let h = h.set_ring(&ring_to)?;
            if !h.is_zero() {
                g.push(h);
            }
        } else {
            // v is independent of V
            p = update(k, len, &lambda, p)?;
            s.push(incr_k(&s[t.1], t.0));
            v.push(vt);
            for i in 0..n {
                if !l.contains(&(i, len)) {
                    l.push((i, len));
                }
            }
            sort(&mut l, &s);
        }
        l.retain(|&(kk, ll)| {
            let m = incr_k(&s[ll], kk);
            g.iter().all(|h| monomial_div(&m, &h.lm()).is_none())
        });
        match l.pop() {
            Some(next) => t = next,
            None => {
                let mut g = g.iter().map(SPoly::monic).collect::<PResult<Vec<_>>>()?;
                sort_desc(&mut g);
                return Ok(g);
            }
        }
    }
}
