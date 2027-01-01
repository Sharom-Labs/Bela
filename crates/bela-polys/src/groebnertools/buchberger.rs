//! `_buchberger`: the improved Buchberger algorithm of Becker and
//! Weispfenning (GROEBNERNEWS2, page 232), with Gebauer and Moeller's
//! criteria for discarding pairs.

use std::collections::BTreeSet;
use std::sync::Arc;

use bela_par::work::charge;

use super::{key, monomial_div, monomial_lcm, monomial_mul, sort_desc, spoly};
use crate::domain::{Coef, PResult, within_work};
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
        // Past a limit arithmetic gives anything, which must not get into the set.
        within_work()?;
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

/// Buchberger's algorithm, which can stop at any time and go on later.
pub(crate) struct Completion {
    ring: Arc<PolyRing>,
    /// The generators as the last round left them, and what this round has made
    /// of the first ones.
    given: Vec<SPoly>,
    round: Vec<SPoly>,
    at: usize,
    /// What follows once a round changes nothing.
    pairs: Option<Pairs>,
}

struct Pairs {
    basis: Basis,
    /// The polynomials that no later one makes redundant.
    g: BTreeSet<usize>,
    waiting: BTreeSet<(usize, usize)>,
    /// How many of `g` are reduced, and what they are then.
    done: usize,
    reduced: BTreeSet<usize>,
}

impl Pairs {
    fn new(f: Vec<SPoly>, ring: &PolyRing) -> Pairs {
        let leads = f.iter().map(SPoly::lm).collect();
        let basis = Basis { f, leads };
        let mut todo: BTreeSet<usize> = (0..basis.f.len()).collect();
        let (mut g, mut waiting) = (BTreeSet::new(), BTreeSet::new());
        while !todo.is_empty() {
            // the polynomial with the least leading monomial
            let ih = *todo
                .iter()
                .min_by_key(|&&i| key(ring, &basis.lm(i)))
                .expect("nonempty");
            todo.remove(&ih);
            (g, waiting) = basis.update(g, waiting, ih);
        }
        Pairs {
            basis,
            g,
            waiting,
            done: 0,
            reduced: BTreeSet::new(),
        }
    }
}

impl Completion {
    pub(crate) fn new(f: &[SPoly], ring: &Arc<PolyRing>) -> Completion {
        Completion {
            ring: ring.clone(),
            given: f.to_vec(),
            round: vec![],
            at: 0,
            pairs: None,
        }
    }

    /// The bits of the longest coefficient there is.
    pub(crate) fn longest(&self) -> u64 {
        let given = self.given.iter().chain(&self.round);
        let all = given.chain(self.pairs.iter().flat_map(|p| &p.basis.f));
        let bits = |c: &Coef| c.as_rat().numer().bits().max(c.as_rat().denom().bits());
        let terms = all.flat_map(|f| f.terms.values());
        terms.map(bits).max().unwrap_or(0)
    }

    /// Go on to the reduced basis. After a limit or an interrupt the next call
    /// goes on where this one was: a step changes the state only when it is
    /// complete and nothing has stopped it.
    pub(crate) fn go_on(&mut self) -> PResult<Vec<SPoly>> {
        let ring = self.ring.clone();
        // reduce the initial polynomials ([BW] page 203)
        while self.pairs.is_none() {
            while let Some(f) = self.given.get(self.at) {
                let r = super::normal::normal_monic(f, &self.given[..self.at])?;
                within_work()?;
                if !r.is_zero() {
                    self.round.push(r);
                }
                self.at += 1;
            }
            let round = std::mem::take(&mut self.round);
            self.at = 0;
            if round == self.given {
                self.pairs = Some(Pairs::new(round, &ring));
            } else {
                self.given = round;
            }
        }
        let pairs = self.pairs.as_mut().expect("just made");
        while !pairs.waiting.is_empty() {
            // Choosing the pair, and the criteria for each if there is something new.
            charge(4 * pairs.waiting.len());
            within_work()?;
            let basis = &mut pairs.basis;
            // the pair with the least lcm of leading monomials
            let pair = *pairs
                .waiting
                .iter()
                .min_by_key(|(i, j)| key(&ring, &monomial_lcm(&basis.lm(*i), &basis.lm(*j))))
                .expect("nonempty");
            let h = spoly(&basis.f[pair.0], &basis.f[pair.1]);
            // dividing by the smaller leading monomials first ([Cox] page 111)
            let mut g1: Vec<usize> = pairs.g.iter().copied().collect();
            g1.sort_by_cached_key(|&i| key(&ring, &basis.lm(i)));
            let new = basis.normal(&h, &g1)?;
            if let Some(ih) = new {
                // From copies: a panic past a limit is caught, and the next
                // call must not find the sets half done.
                let mut waiting = pairs.waiting.clone();
                waiting.remove(&pair);
                (pairs.g, pairs.waiting) = basis.update(pairs.g.clone(), waiting, ih);
            } else {
                pairs.waiting.remove(&pair);
            }
        }
        // reduce the basis
        while let Some(&ig) = pairs.g.iter().nth(pairs.done) {
            let others: Vec<usize> = pairs.g.iter().copied().filter(|&i| i != ig).collect();
            let p = pairs.basis.f[ig].clone();
            if let Some(i) = pairs.basis.normal(&p, &others)? {
                pairs.reduced.insert(i);
            }
            pairs.done += 1;
        }
        let mut out: Vec<SPoly> = pairs
            .reduced
            .iter()
            .map(|&i| pairs.basis.f[i].clone())
            .collect();
        sort_desc(&mut out);
        Ok(out)
    }
}

/// `_buchberger(f, ring)`: the reduced, monic Groebner basis over a field,
/// sorted by decreasing leading monomial.
pub fn buchberger(f: &[SPoly], ring: &Arc<PolyRing>) -> PResult<Vec<SPoly>> {
    Completion::new(f, ring).go_on()
}
