//! `_buchberger`: the improved Buchberger algorithm of Becker and
//! Weispfenning (GROEBNERNEWS2, page 232), with Gebauer and Moeller's
//! criteria for discarding pairs.

use std::collections::BTreeSet;
use std::sync::Arc;

use bela_par::work::charge;

use super::{key, monomial_div, monomial_lcm, monomial_mul, sort_desc, spoly};
use crate::domain::{PResult, within_work};
use crate::rings::{PolyRing, SPoly};

/// The working set: the polynomials found so far, by index.
struct Basis {
    f: Vec<SPoly>,
    /// The leading monomials: finding one looks at each term.
    leads: Vec<Vec<usize>>,
}

impl Basis {
    fn lm(&self, i: usize) -> Vec<usize> {
        self.leads[i].clone()
    }

    /// `normal(g, J)`: the monic remainder of `g` by `f[J]`, added to the
    /// set if new; its index, or `None` when it is zero.
    fn normal(&mut self, g: &SPoly, j: &[usize]) -> PResult<Option<usize>> {
        // The copies.
        charge(j.iter().map(|&i| self.f[i].terms.len()).sum());
        let divisors: Vec<SPoly> = j.iter().map(|&i| self.f[i].clone()).collect();
        let h = super::normal::normal_monic(g, &divisors)?;
        if h.is_zero() {
            return Ok(None);
        }
        if let Some(i) = self.f.iter().position(|p| *p == h) {
            return Ok(Some(i));
        }
        self.leads.push(h.lm());
        self.f.push(h);
        Ok(Some(self.f.len() - 1))
    }

    /// `update(G, B, ih)`: add `f[ih]` to the basis `G` and its pairs to
    /// the critical pairs `B`, dropping the redundant ones ([BW] page 230).
    fn update(
        &self,
        g: BTreeSet<usize>,
        b: BTreeSet<(usize, usize)>,
        ih: usize,
    ) -> (BTreeSet<usize>, BTreeSet<(usize, usize)>) {
        let mh = self.lm(ih);
        // new pairs (h, g), g in G
        let mut c: Vec<usize> = g.iter().copied().collect();
        let mut d: Vec<(usize, usize)> = vec![];
        while let Some(ig) = c.pop() {
            let mg = self.lm(ig);
            let lcm_hg = monomial_lcm(&mh, &mg);
            let lcm_divides = |ip: usize| {
                let m = monomial_lcm(&mh, &self.lm(ip));
                monomial_div(&lcm_hg, &m).is_some()
            };
            if monomial_mul(&mh, &mg) == lcm_hg
                || (!c.iter().any(|&ip| lcm_divides(ip)) && !d.iter().any(|pr| lcm_divides(pr.1)))
            {
                d.push((ih, ig));
            }
        }
        let mut e = BTreeSet::new();
        for (ih, ig) in d {
            let mg = self.lm(ig);
            if monomial_mul(&mh, &mg) != monomial_lcm(&mh, &mg) {
                e.insert((ih, ig));
            }
        }
        // old pairs
        let mut b_new = BTreeSet::new();
        for (ig1, ig2) in b {
            let (mg1, mg2) = (self.lm(ig1), self.lm(ig2));
            let lcm12 = monomial_lcm(&mg1, &mg2);
            if monomial_div(&lcm12, &mh).is_none()
                || monomial_lcm(&mg1, &mh) == lcm12
                || monomial_lcm(&mg2, &mh) == lcm12
            {
                b_new.insert((ig1, ig2));
            }
        }
        b_new.extend(e);
        // polynomials whose leading monomial h's doesn't divide
        let mut g_new: BTreeSet<usize> = g
            .into_iter()
            .filter(|&ig| monomial_div(&self.lm(ig), &mh).is_none())
            .collect();
        g_new.insert(ih);
        (g_new, b_new)
    }
}

/// `_buchberger(f, ring)`: the reduced, monic Groebner basis over a field,
/// sorted by decreasing leading monomial.
pub fn buchberger(f: &[SPoly], ring: &Arc<PolyRing>) -> PResult<Vec<SPoly>> {
    if f.is_empty() {
        return Ok(vec![]);
    }
    // reduce the initial polynomials ([BW] page 203)
    let mut f1 = f.to_vec();
    let f = loop {
        let f0 = std::mem::take(&mut f1);
        for i in 0..f0.len() {
            let r = super::normal::normal_monic(&f0[i], &f0[..i])?;
            if !r.is_zero() {
                f1.push(r);
            }
        }
        if f0 == f1 {
            break f0;
        }
    };
    let leads = f.iter().map(SPoly::lm).collect();
    let mut basis = Basis { f, leads };
    let mut todo: BTreeSet<usize> = (0..basis.f.len()).collect();
    let mut g = BTreeSet::new();
    let mut cp = BTreeSet::new();
    while !todo.is_empty() {
        // the polynomial with the least leading monomial
        let ih = *todo
            .iter()
            .min_by_key(|&&i| key(ring, &basis.lm(i)))
            .expect("nonempty");
        todo.remove(&ih);
        (g, cp) = basis.update(g, cp, ih);
    }
    while !cp.is_empty() {
        // Choosing the pair, and the criteria for each if there is something new.
        charge(4 * cp.len());
        within_work()?;
        // the pair with the least lcm of leading monomials
        let pair = *cp
            .iter()
            .min_by_key(|(i, j)| key(ring, &monomial_lcm(&basis.lm(*i), &basis.lm(*j))))
            .expect("nonempty");
        cp.remove(&pair);
        let h = spoly(&basis.f[pair.0], &basis.f[pair.1]);
        // dividing by the smaller leading monomials first ([Cox] page 111)
        let mut g1: Vec<usize> = g.iter().copied().collect();
        g1.sort_by_cached_key(|&i| key(ring, &basis.lm(i)));
        if let Some(ih) = basis.normal(&h, &g1)? {
            (g, cp) = basis.update(g, cp, ih);
        }
    }
    // reduce the basis
    let mut gr = BTreeSet::new();
    for &ig in &g {
        let others: Vec<usize> = g.iter().copied().filter(|&i| i != ig).collect();
        let p = basis.f[ig].clone();
        if let Some(i) = basis.normal(&p, &others)? {
            gr.insert(i);
        }
    }
    let mut out: Vec<SPoly> = gr.into_iter().map(|i| basis.f[i].clone()).collect();
    sort_desc(&mut out);
    Ok(out)
}
