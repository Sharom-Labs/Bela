//! Groebner bases (`sympy/polys/groebnertools.py`): Buchberger's algorithm
//! over a field, giving the reduced basis.
//!
//! The reduced Groebner basis of an ideal is unique for a monomial order,
//! so any correct algorithm gives SymPy's basis; it is returned monic,
//! sorted by decreasing leading monomial, as SymPy's `_groebner` does.

use std::cmp::Ordering;

use crate::domain::{Coef, Dom, PResult};
use crate::orderings::MonomialOrder;

mod fraction_free;
pub mod lift;
use lift::{Row, Work};

/// A monomial order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonomOrder {
    Lex,
    Grlex,
    Grevlex,
}

impl MonomOrder {
    /// Compare two monomials.
    pub fn cmp(self, a: &[u32], b: &[u32]) -> Ordering {
        let deg = |m: &[u32]| m.iter().map(|&e| u64::from(e)).sum::<u64>();
        match self {
            MonomOrder::Lex => a.cmp(b),
            MonomOrder::Grlex => deg(a).cmp(&deg(b)).then_with(|| a.cmp(b)),
            MonomOrder::Grevlex => deg(a).cmp(&deg(b)).then_with(|| {
                // the reversed monomials compared, the result reversed
                for (x, y) in a.iter().rev().zip(b.iter().rev()) {
                    match x.cmp(y) {
                        Ordering::Equal => continue,
                        o => return o.reverse(),
                    }
                }
                Ordering::Equal
            }),
        }
    }
}

/// A sparse polynomial: its terms by decreasing monomial.
#[derive(Clone, Debug, PartialEq)]
pub struct GPoly {
    pub terms: Vec<(Vec<u32>, Coef)>,
}

impl GPoly {
    /// The polynomial with these terms (zero coefficients dropped,
    /// like monomials added).
    pub fn new(mut terms: Vec<(Vec<u32>, Coef)>, dom: &Dom, order: MonomOrder) -> GPoly {
        terms.sort_by(|a, b| order.cmp(&b.0, &a.0));
        let mut out: Vec<(Vec<u32>, Coef)> = vec![];
        for (m, c) in terms {
            match out.last_mut() {
                Some((lm, lc)) if *lm == m => *lc = dom.add(lc, &c),
                _ => out.push((m, c)),
            }
        }
        out.retain(|(_, c)| !c.is_zero());
        GPoly { terms: out }
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    fn lm(&self) -> &[u32] {
        &self.terms[0].0
    }

    fn lc(&self) -> &Coef {
        &self.terms[0].1
    }

    fn monic(&self, dom: &Dom) -> PResult<GPoly> {
        if self.is_zero() {
            return Ok(self.clone());
        }
        let lc = self.lc().clone();
        let mut terms = vec![];
        for (m, c) in &self.terms {
            terms.push((m.clone(), dom.exquo(c, &lc)?));
        }
        Ok(GPoly { terms })
    }

    /// Cancel a leading term after exact division has established that
    /// c*x**m*LT(g) = LT(self). Consume the working terms instead of cloning
    /// them, and never multiply/add the already-cancelled coefficients.
    fn cancel_leading(self, g: &GPoly, m: &[u32], c: &Coef, dom: &Dom, order: MonomOrder) -> GPoly {
        let mut terms = self.terms;
        terms.remove(0);
        for (gm, gc) in &g.terms[1..] {
            let mono = gm.iter().zip(m).map(|(a, b)| a + b).collect();
            terms.push((mono, dom.neg(&dom.mul(c, gc))));
        }
        GPoly::new(terms, dom, order)
    }

    /// `self - c*x**m*g`.
    fn sub_mul_term(&self, g: &GPoly, m: &[u32], c: &Coef, dom: &Dom, order: MonomOrder) -> GPoly {
        let mut terms = self.terms.clone();
        for (gm, gc) in &g.terms {
            let mono: Vec<u32> = gm.iter().zip(m).map(|(a, b)| a + b).collect();
            terms.push((mono, dom.neg(&dom.mul(c, gc))));
        }
        GPoly::new(terms, dom, order)
    }
}

fn divides(a: &[u32], b: &[u32]) -> bool {
    a.iter().zip(b).all(|(x, y)| x <= y)
}

fn lcm(a: &[u32], b: &[u32]) -> Vec<u32> {
    a.iter().zip(b).map(|(x, y)| *x.max(y)).collect()
}

/// The normal form of `f` modulo `g` (full reduction).
fn reduce(f: &GPoly, g: &[GPoly], dom: &Dom, order: MonomOrder) -> PResult<GPoly> {
    reduce_with::<false>(f, g, dom, order, &mut Work::default(), |_, _, _, _| Ok(()))
}

fn reduce_with<const TRACK: bool>(
    f: &GPoly,
    g: &[GPoly],
    dom: &Dom,
    order: MonomOrder,
    work: &mut Work,
    mut quotient: impl FnMut(usize, &[u32], &Coef, &mut Work) -> PResult<()>,
) -> PResult<GPoly> {
    let mut p = f.clone();
    let mut r: Vec<(Vec<u32>, Coef)> = vec![];
    while !p.is_zero() {
        let (m, c) = p.terms[0].clone();
        let mut divided = false;
        if TRACK {
            work.charge(p.terms.len() + g.len())?;
        }
        for (i, gi) in g.iter().enumerate() {
            if divides(gi.lm(), &m) {
                let q: Vec<u32> = m.iter().zip(gi.lm()).map(|(a, b)| a - b).collect();
                let qc = dom.exquo(&c, gi.lc())?;
                if TRACK {
                    work.charge(gi.terms.len())?;
                    quotient(i, &q, &qc, work)?;
                }
                p = if dom.is_exact() {
                    p.cancel_leading(gi, &q, &qc, dom, order)
                } else {
                    p.sub_mul_term(gi, &q, &qc, dom, order)
                };
                if TRACK {
                    work.check(&p)?;
                }
                divided = true;
                break;
            }
        }
        if !divided {
            r.push((m, c));
            p.terms.remove(0);
        }
    }
    Ok(GPoly { terms: r })
}

/// Complete a basis using Buchberger's pair strategy. Provenance is compiled
/// out for ordinary basis calls; lift needs completion but not minimization.
fn complete<const TRACK: bool>(
    polys: &[GPoly],
    dom: &Dom,
    order: MonomOrder,
    work: &mut Work,
) -> PResult<(Vec<GPoly>, Vec<Row>)> {
    let mut basis = vec![];
    let mut rows = vec![];
    for (i, f) in polys.iter().enumerate() {
        if !f.is_zero() {
            if TRACK {
                work.charge(f.terms.len() + polys.len())?;
            }
            let monic = f.monic(dom)?;
            if TRACK {
                work.check(&monic)?;
                let mut row = lift::zero_row(polys.len());
                row[i]
                    .terms
                    .push((vec![0; f.lm().len()], dom.exquo(&dom.one(), f.lc())?));
                rows.push(row);
            }
            basis.push(monic);
        }
    }
    if TRACK {
        work.charge(basis.len().saturating_mul(basis.len()))?;
    }
    let mut pairs: Vec<(usize, usize)> = vec![];
    for j in 0..basis.len() {
        for i in 0..j {
            pairs.push((i, j));
        }
    }
    while !pairs.is_empty() {
        if TRACK {
            work.charge(pairs.len())?;
        }
        // the normal selection strategy: the pair of least lcm
        let (k, _) = pairs
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let la = lcm(basis[a.0].lm(), basis[a.1].lm());
                let lb = lcm(basis[b.0].lm(), basis[b.1].lm());
                order.cmp(&la, &lb)
            })
            .expect("pairs");
        let (i, j) = pairs.remove(k);
        // Buchberger's first criterion: coprime leading monomials
        let (li, lj) = (basis[i].lm(), basis[j].lm());
        if li.iter().zip(lj).all(|(a, b)| *a == 0 || *b == 0) {
            continue;
        }
        let (f, g) = (&basis[i], &basis[j]);
        let l = lcm(li, lj);
        let mf: Vec<u32> = l.iter().zip(li).map(|(a, b)| a - b).collect();
        let mg: Vec<u32> = l.iter().zip(lj).map(|(a, b)| a - b).collect();
        let cf = dom.exquo(&dom.one(), f.lc())?;
        let cg = dom.exquo(&dom.one(), g.lc())?;
        if TRACK {
            work.charge(f.terms.len() + g.terms.len())?;
        }
        let zero = GPoly { terms: vec![] };
        let s = zero
            .sub_mul_term(f, &mf, &dom.neg(&cf), dom, order)
            .sub_mul_term(g, &mg, &cg, dom, order);
        let mut row = vec![];
        if TRACK {
            work.check(&s)?;
            row = lift::zero_row(polys.len());
            lift::subtract(&mut row, &rows[i], &mf, &dom.neg(&cf), order, work)?;
            lift::subtract(&mut row, &rows[j], &mg, &cg, order, work)?;
        }
        let h = reduce_with::<TRACK>(&s, &basis, dom, order, work, |k, m, c, work| {
            if TRACK {
                lift::subtract(&mut row, &rows[k], m, c, order, work)?;
            }
            Ok(())
        })?;
        if h.is_zero() {
            continue;
        }
        let monic = h.monic(dom)?;
        if TRACK {
            work.check(&monic)?;
            let scale = dom.exquo(&dom.one(), h.lc())?;
            let mut scaled = lift::zero_row(polys.len());
            lift::subtract(
                &mut scaled,
                &row,
                &vec![0; h.lm().len()],
                &dom.neg(&scale),
                order,
                work,
            )?;
            rows.push(scaled);
            work.charge(basis.len())?;
        }
        let n = basis.len();
        basis.push(monic);
        for i in 0..n {
            pairs.push((i, n));
        }
    }
    Ok((basis, rows))
}

/// The reduced Groebner basis of `polys` over the field `dom`: monic,
/// sorted by decreasing leading monomial; `[1]` for the unit ideal and
/// `[]` for the zero ideal.
pub fn groebner(polys: &[GPoly], dom: &Dom, order: MonomOrder) -> PResult<Vec<GPoly>> {
    if let Some(basis) = fraction_free::groebner(polys, dom, order)? {
        return Ok(basis);
    }
    if let Some(basis) = prime_field(polys, dom, order)? {
        return Ok(basis);
    }
    groebner_field(polys, dom, order)
}

/// The reduced basis by F4 over a word-size prime field.
fn prime_field(polys: &[GPoly], dom: &Dom, order: MonomOrder) -> PResult<Option<Vec<GPoly>>> {
    let Some(variables) = polys.iter().find(|f| !f.is_zero()).map(|f| f.lm().len()) else {
        return Ok(None);
    };
    let order = match order {
        MonomOrder::Lex => MonomialOrder::Lex,
        MonomOrder::Grlex => MonomialOrder::Grlex,
        MonomOrder::Grevlex => MonomialOrder::Grevlex,
    };
    let terms = polys.iter().map(|f| {
        f.terms
            .iter()
            .map(|(m, c)| (m.iter().map(|&e| e as usize).collect(), c))
    });
    let basis = crate::f4::groebner_terms(terms, variables, dom, order)?;
    Ok(basis.map(|basis| {
        let term = |(m, c): (Vec<usize>, Coef)| (m.iter().map(|&e| e as u32).collect(), c);
        basis
            .into_iter()
            .map(|f| GPoly {
                terms: f.into_iter().map(term).collect(),
            })
            .collect()
    }))
}

/// The reduced basis by Buchberger's algorithm with field arithmetic.
fn groebner_field(polys: &[GPoly], dom: &Dom, order: MonomOrder) -> PResult<Vec<GPoly>> {
    let (basis, _) = complete::<false>(polys, dom, order, &mut Work::default())?;
    // the reduced basis
    let mut min: Vec<GPoly> = vec![];
    for (i, f) in basis.iter().enumerate() {
        let redundant = basis
            .iter()
            .enumerate()
            .any(|(j, g)| j != i && divides(g.lm(), f.lm()) && (g.lm() != f.lm() || j < i));
        if !redundant {
            min.push(f.clone());
        }
    }
    let mut reduced = vec![];
    for i in 0..min.len() {
        let others: Vec<GPoly> = min
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, g)| g.clone())
            .collect();
        let r = reduce(&min[i], &others, dom, order)?;
        reduced.push(r.monic(dom)?);
    }
    reduced.sort_by(|a, b| order.cmp(b.lm(), a.lm()));
    Ok(reduced)
}

#[cfg(test)]
#[path = "groebner/leading_cancellation_tests.rs"]
mod leading_cancellation_tests;
