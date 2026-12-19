//! Buchberger's algorithm over a rational function field `K(t)` with
//! polynomial coefficients from `K[t]` (fraction-free).
//!
//! Over `K(t)` every coefficient operation cancels a fraction with a
//! polynomial gcd. Here denominators are cleared once, reduction steps are
//! pseudo-reductions `a*p - c*x**q*g` (with `a` and `c` divided by their
//! gcd), and content is removed once per reduced polynomial. Every
//! polynomial is a nonzero `K(t)` multiple of the one the field algorithm
//! computes at the same step: the leading monomials, the divisor choices,
//! the pair sequence, and the zero tests are the same. Only the final
//! basis is made monic over `K(t)`, so the result is the field algorithm's.

use std::sync::Arc;

use super::{GPoly, MonomOrder, divides, lcm};
use crate::domain::{Coef, Dom, PResult};
use crate::fields::Fraction;
use crate::rings::{PolyRing, SPoly};

type Term = (Vec<u32>, SPoly);

/// The reduced Groebner basis computed fraction-free, when `dom` is a
/// fraction field over `ZZ[t]` or `QQ[t]`; `None` for any other domain.
pub(super) fn groebner(
    polys: &[GPoly],
    dom: &Dom,
    order: MonomOrder,
) -> PResult<Option<Vec<GPoly>>> {
    let Dom::Frac(ring) = dom else {
        return Ok(None);
    };
    if !matches!(ring.dom, Dom::ZZ | Dom::QQ) {
        return Ok(None);
    }
    let mut input = vec![];
    for f in polys {
        match clear(f, ring)? {
            Some(p) => input.push(p),
            None => return Ok(None),
        }
    }
    let field = Field { ring };
    let basis = field.complete(&input, order)?;
    let mut min: Vec<&Vec<Term>> = vec![];
    for (i, f) in basis.iter().enumerate() {
        let redundant = basis
            .iter()
            .enumerate()
            .any(|(j, g)| j != i && divides(&g[0].0, &f[0].0) && (g[0].0 != f[0].0 || j < i));
        if !redundant {
            min.push(f);
        }
    }
    let mut reduced = vec![];
    for i in 0..min.len() {
        let others: Vec<&Vec<Term>> = min
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, g)| *g)
            .collect();
        let r = field.reduce(min[i], &others, order)?;
        reduced.push(monic(&r)?);
    }
    reduced.sort_by(|a, b| order.cmp(b.lm(), a.lm()));
    Ok(Some(reduced))
}

/// `f` times the lcm of its denominators: polynomial coefficients, or
/// `None` when a coefficient is not a machine-word fraction.
fn clear(f: &GPoly, ring: &Arc<PolyRing>) -> PResult<Option<Vec<Term>>> {
    let mut fracs = vec![];
    for (_, c) in &f.terms {
        let Coef::Frac(q) = c else { return Ok(None) };
        if q.ring != *ring {
            return Ok(None);
        }
        fracs.push(q);
    }
    let mut l = SPoly::one(ring);
    for q in &fracs {
        if !q.denom.is_one() {
            l = l.lcm(&q.denom)?;
        }
    }
    let mut out = vec![];
    for ((m, _), q) in f.terms.iter().zip(&fracs) {
        let c = if q.denom.is_one() {
            q.numer.mul(&l)
        } else {
            q.numer.mul(&l.exquo(&q.denom)?)
        };
        out.push((m.clone(), c));
    }
    Ok(Some(out))
}

/// `f` divided by its leading coefficient, over the fraction field.
fn monic(f: &[Term]) -> PResult<GPoly> {
    let Some((_, lc)) = f.first() else {
        return Ok(GPoly { terms: vec![] });
    };
    let mut terms = vec![];
    for (m, c) in f {
        let q = Fraction::new(c.clone(), lc.clone())?;
        terms.push((m.clone(), Coef::Frac(Arc::new(q))));
    }
    Ok(GPoly { terms })
}

struct Field<'a> {
    ring: &'a Arc<PolyRing>,
}

impl Field<'_> {
    /// `(a/h, c/h)` for `h = gcd(a, c)`, folding a constant `a/h` into
    /// `c/h` when the ground domain is a field.
    fn scales(&self, a: &SPoly, c: &SPoly) -> PResult<(SPoly, SPoly)> {
        if a.is_one() {
            return Ok((a.clone(), c.clone()));
        }
        let k = &self.ring.dom;
        if a.is_ground() && k.is_field() {
            return Ok((SPoly::one(self.ring), c.quo_ground(&a.constant())?));
        }
        let h = a.gcd(c)?;
        let (a, c) = if h.is_one() {
            (a.clone(), c.clone())
        } else {
            (a.exquo(&h)?, c.exquo(&h)?)
        };
        if !a.is_one() && a.is_ground() && k.is_field() {
            return Ok((SPoly::one(self.ring), c.quo_ground(&a.constant())?));
        }
        Ok((a, c))
    }

    /// `a*f - c*x**m*g` for sorted `f` and `g`, both without their leading
    /// terms (which cancel), merged in decreasing monomial order.
    fn combine(
        &self,
        a: &SPoly,
        f: &[Term],
        c: &SPoly,
        m: &[u32],
        g: &[Term],
        order: MonomOrder,
    ) -> Vec<Term> {
        let scale_f = !a.is_one();
        let mut out = Vec::with_capacity(f.len() + g.len());
        let (mut i, mut j) = (0, 0);
        let shifted = |j: usize| -> Vec<u32> { g[j].0.iter().zip(m).map(|(x, y)| x + y).collect() };
        let mut gm = (j < g.len()).then(|| shifted(j));
        while i < f.len() || j < g.len() {
            let ord = match (&gm, f.get(i)) {
                (None, _) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(gm), Some((fm, _))) => order.cmp(fm, gm),
            };
            match ord {
                std::cmp::Ordering::Greater => {
                    let (fm, fc) = &f[i];
                    out.push((fm.clone(), if scale_f { fc.mul(a) } else { fc.clone() }));
                    i += 1;
                }
                std::cmp::Ordering::Less => {
                    out.push((gm.take().expect("g term"), c.mul(&g[j].1).neg()));
                    j += 1;
                    gm = (j < g.len()).then(|| shifted(j));
                }
                std::cmp::Ordering::Equal => {
                    let (fm, fc) = &f[i];
                    let fa = if scale_f { fc.mul(a) } else { fc.clone() };
                    let v = fa.sub(&c.mul(&g[j].1));
                    if !v.is_zero() {
                        out.push((fm.clone(), v));
                    }
                    i += 1;
                    j += 1;
                    gm = (j < g.len()).then(|| shifted(j));
                }
            }
        }
        out
    }

    /// `f` divided by the gcd of its coefficients.
    fn primitive(&self, mut f: Vec<Term>) -> PResult<Vec<Term>> {
        let Some((_, first)) = f.first() else {
            return Ok(f);
        };
        let k = &self.ring.dom;
        let mut content = first.clone();
        for (_, c) in &f[1..] {
            if content.is_one() || (k.is_field() && content.is_ground()) {
                break;
            }
            content = content.gcd(c)?;
        }
        if content.is_one() {
            return Ok(f);
        }
        if content.is_ground() {
            if !k.is_field() {
                let c = content.constant();
                for t in &mut f {
                    t.1 = t.1.quo_ground(&c)?;
                }
            }
            return Ok(f);
        }
        for t in &mut f {
            t.1 = t.1.exquo(&content)?;
        }
        Ok(f)
    }

    /// A `K(t)` multiple of the normal form of `f` modulo `g`: the field
    /// algorithm's reduction steps, scaled to stay polynomial.
    fn reduce(&self, f: &[Term], g: &[&Vec<Term>], order: MonomOrder) -> PResult<Vec<Term>> {
        let mut p = f.to_vec();
        let mut r: Vec<Term> = vec![];
        while let Some((m, c)) = p.first() {
            let Some(gi) = g.iter().find(|gi| divides(&gi[0].0, m)) else {
                let t = p.remove(0);
                r.push(t);
                continue;
            };
            let q: Vec<u32> = m.iter().zip(&gi[0].0).map(|(a, b)| a - b).collect();
            let (a, c) = self.scales(&gi[0].1, c)?;
            if !a.is_one() {
                for t in &mut r {
                    t.1 = t.1.mul(&a);
                }
            }
            p = self.combine(&a, &p[1..], &c, &q, &gi[1..], order);
        }
        self.primitive(r)
    }

    fn complete(&self, polys: &[Vec<Term>], order: MonomOrder) -> PResult<Vec<Vec<Term>>> {
        let mut basis = vec![];
        for f in polys {
            if !f.is_empty() {
                basis.push(self.primitive(f.clone())?);
            }
        }
        let mut pairs: Vec<(usize, usize)> = vec![];
        for j in 0..basis.len() {
            for i in 0..j {
                pairs.push((i, j));
            }
        }
        let lm = |f: &Vec<Term>| -> Vec<u32> { f[0].0.clone() };
        while !pairs.is_empty() {
            let (k, _) = pairs
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let la = lcm(&basis[a.0][0].0, &basis[a.1][0].0);
                    let lb = lcm(&basis[b.0][0].0, &basis[b.1][0].0);
                    order.cmp(&la, &lb)
                })
                .expect("pairs");
            let (i, j) = pairs.remove(k);
            let (li, lj) = (lm(&basis[i]), lm(&basis[j]));
            if li.iter().zip(&lj).all(|(a, b)| *a == 0 || *b == 0) {
                continue;
            }
            let l = lcm(&li, &lj);
            let mf: Vec<u32> = l.iter().zip(&li).map(|(a, b)| a - b).collect();
            let mg: Vec<u32> = l.iter().zip(&lj).map(|(a, b)| a - b).collect();
            let (f, g) = (&basis[i], &basis[j]);
            // lc(g)/h * x**mf * f - lc(f)/h * x**mg * g
            let (b, a) = self.scales(&f[0].1, &g[0].1)?;
            let shifted_f: Vec<Term> = f[1..]
                .iter()
                .map(|(m, c)| (m.iter().zip(&mf).map(|(x, y)| x + y).collect(), c.clone()))
                .collect();
            let s = self.combine(&a, &shifted_f, &b, &mg, &g[1..], order);
            let refs: Vec<&Vec<Term>> = basis.iter().collect();
            let h = self.reduce(&s, &refs, order)?;
            if h.is_empty() {
                continue;
            }
            let n = basis.len();
            basis.push(h);
            for i in 0..n {
                pairs.push((i, n));
            }
        }
        Ok(basis)
    }
}

#[cfg(test)]
#[path = "fraction_free_tests.rs"]
mod tests;
