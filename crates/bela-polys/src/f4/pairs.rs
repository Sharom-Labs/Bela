//! The critical pairs, and the criteria of Gebauer and Moeller ("On an
//! installation of Buchberger's algorithm", J. Symb. Comp. 6, 1988) for
//! those that need no reduction.

use std::cmp::Ordering;

use super::monomials::{Layout, Table};

#[derive(Clone, Copy, Debug)]
pub(super) struct Pair {
    pub(super) first: u32,
    pub(super) second: u32,
    /// The least common multiple of the leading monomials, in `Pairs::lcms`.
    pub(super) lcm: u32,
}

pub(super) struct Pairs {
    pub(super) lcms: Table,
    pub(super) waiting: Vec<Pair>,
}

/// What the pairs need of a polynomial.
#[derive(Clone, Debug)]
pub(super) struct Lead {
    pub(super) words: Vec<u64>,
    pub(super) degree: u64,
}

impl Lead {
    pub(super) fn view(&self) -> (u64, &[u64]) {
        (self.degree, &self.words)
    }
}

/// Which of two pairs with these lcms is reduced first (the normal strategy).
/// In a graded order those of the least degree are reduced together. In the
/// lexicographic order that would take far too many pairs at a time: there
/// it's the pairs with the least lcm.
pub(super) fn compare_turn(layout: &Layout, a: (u64, &[u64]), b: (u64, &[u64])) -> Ordering {
    if layout.is_graded() {
        a.0.cmp(&b.0)
    } else {
        layout.compare(a, b)
    }
}

struct Candidate {
    pair: Pair,
    lcm_degree: u64,
    coprime: bool,
}

impl Pairs {
    pub(super) fn new() -> Pairs {
        Pairs {
            lcms: Table::new(),
            waiting: vec![],
        }
    }

    /// Add the pairs of the polynomial `new` with the `active` ones, and drop
    /// the pairs that it makes redundant.
    pub(super) fn update(&mut self, layout: &Layout, leads: &[Lead], active: &[u32], new: u32) {
        let lead = &leads[new as usize];
        let lcms = &mut self.lcms;
        let mut scratch = Vec::with_capacity(layout.words);
        let mut candidates: Vec<Candidate> = Vec::with_capacity(active.len());
        for &i in active {
            let other = &leads[i as usize];
            scratch.clear();
            layout.lcm(&other.words, &lead.words, &mut scratch);
            let lcm = lcms.insert(layout, &scratch);
            let lcm_degree = lcms.degree(lcm);
            candidates.push(Candidate {
                pair: Pair {
                    first: i,
                    second: new,
                    lcm,
                },
                lcm_degree,
                coprime: lcm_degree == other.degree + lead.degree,
            });
        }
        self.waiting.retain(|p| {
            let words = lcms.words(layout, p.lcm);
            let mut same = |i: u32| {
                scratch.clear();
                layout.lcm(&leads[i as usize].words, &lead.words, &mut scratch);
                scratch == words
            };
            !layout.divides(&lead.words, words) || same(p.first) || same(p.second)
        });
        // A pair is redundant if the lcm of another one divides its lcm. Of
        // those with the same lcm one remains, and none if the leading
        // monomials of one are coprime.
        candidates.sort_by_key(|c| (c.lcm_degree, c.pair.lcm, !c.coprime, c.pair.first));
        let mut kept: Vec<u64> = vec![];
        for c in candidates {
            let words = lcms.words(layout, c.pair.lcm);
            if kept
                .chunks_exact(layout.words)
                .any(|k| layout.divides(k, words))
            {
                continue;
            }
            kept.extend_from_slice(words);
            if !c.coprime {
                self.waiting.push(c.pair);
            }
        }
    }

    fn lcm(&self, layout: &Layout, pair: &Pair) -> (u64, &[u64]) {
        (
            self.lcms.degree(pair.lcm),
            self.lcms.words(layout, pair.lcm),
        )
    }

    /// The least common multiple of a pair whose turn it is.
    pub(super) fn next(&self, layout: &Layout) -> Option<Lead> {
        let lcms = self.waiting.iter().map(|p| self.lcm(layout, p));
        let (degree, words) = lcms.min_by(|a, b| compare_turn(layout, *a, *b))?;
        Some(Lead {
            words: words.to_vec(),
            degree,
        })
    }

    /// Remove the pairs whose turn comes with `lcm`, those with the same lcm
    /// together.
    pub(super) fn take(&mut self, layout: &Layout, lcm: &Lead) -> Vec<Pair> {
        let (mut taken, waiting): (Vec<Pair>, Vec<Pair>) = self
            .waiting
            .iter()
            .partition(|p| compare_turn(layout, self.lcm(layout, p), lcm.view()).is_eq());
        self.waiting = waiting;
        taken.sort_by_key(|p| (p.lcm, p.first, p.second));
        taken
    }
}
