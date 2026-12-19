//! Polycyclic groups (SymPy's `pc_groups.py`): the polycyclic sequence
//! of a solvable permutation group, and the collector of its power-
//! commutator presentation (here); exponent vectors and induced
//! sequences are in [`pcgs`].
//!
//! The collector's free group is `x0, x1, ...`, generator `i` standing
//! for the `i`-th element of the polycyclic sequence.

pub mod pcgs;

use num_bigint::BigInt;
use num_traits::ToPrimitive as _;

use crate::free_groups::Word;
use crate::group::PermGroup;
use crate::group::series::group;
use crate::perm::{self, Af};
use crate::{Error, Rand, Result};

/// `polycyclic_group()`: the polycyclic sequence, the series and the
/// relative orders (`None` for a group that is not solvable).
#[allow(clippy::type_complexity)]
pub fn polycyclic_group(
    g: &mut PermGroup,
    rng: &mut dyn Rand,
) -> Result<Option<(Vec<Af>, Vec<PermGroup>, Vec<BigInt>)>> {
    if !g.is_solvable(rng)? {
        return Ok(None);
    }
    let mut der = vec![g.clone()];
    der.extend(g.derived_series(rng)?);
    let mut series: Vec<PermGroup> = vec![der.last().unwrap().clone()];
    let mut seq: Vec<Af> = Vec::new();
    let mut orders: Vec<BigInt> = Vec::new();
    der.reverse();
    for i in 0..der.len() - 1 {
        let mut h = der[i].clone();
        for x in der[i + 1].gens.clone() {
            if !h.contains(&x, true)? {
                let mut gens = vec![x.clone()];
                gens.extend(h.gens.clone());
                h = group(gens);
                series.insert(0, h.clone());
                seq.insert(0, x);
                let o1 = series[0].order();
                let o2 = series[1].order();
                orders.insert(0, o1 / o2);
            }
        }
    }
    Ok(Some((seq, series, orders)))
}

/// A relator's right-hand side: a word, or SymPy's `()` for the identity.
pub type Rhs = Option<Word>;

#[derive(Clone, Debug)]
pub struct Collector {
    pub pcgs: Vec<Af>,
    pub series: Vec<PermGroup>,
    pub relative_order: Vec<i64>,
    /// `pc_presentation`, in insertion order.
    pub presentation: Vec<(Word, Rhs)>,
}

/// The word of the free group for each element of the sequence and its
/// inverse (`perm_to_free`), later entries winning.
fn perm_to_free(pcgs: &[Af]) -> Vec<(Af, Word)> {
    let mut m: Vec<(Af, Word)> = Vec::new();
    let mut set = |k: Af, v: Word| match m.iter_mut().find(|e| e.0 == k) {
        Some(e) => e.1 = v,
        None => m.push((k, v)),
    };
    for (i, g) in pcgs.iter().enumerate() {
        let s = Word::generator(i as u32);
        set(perm::invert(g), s.inverse());
        set(g.clone(), s);
    }
    m
}

fn lookup(m: &[(Af, Word)], k: &Af) -> Result<Word> {
    m.iter()
        .find(|e| e.0 == *k)
        .map(|e| e.1.clone())
        .ok_or_else(|| Error::value("KeyError: Permutation"))
}

impl Collector {
    /// `Collector(pcgs, pc_series, relative_order)`.
    pub fn new(
        pcgs: Vec<Af>,
        series: Vec<PermGroup>,
        relative_order: Vec<i64>,
    ) -> Result<Collector> {
        let mut c = Collector {
            pcgs,
            series,
            relative_order,
            presentation: Vec::new(),
        };
        c.pc_relators()?;
        Ok(c)
    }

    fn rel(&self, k: &Word) -> Result<&Rhs> {
        self.presentation
            .iter()
            .find(|e| e.0 == *k)
            .map(|e| &e.1)
            .ok_or_else(|| Error::value("KeyError: word"))
    }

    fn insert(&mut self, k: Word, v: Rhs) {
        match self.presentation.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 = v,
            None => self.presentation.push((k, v)),
        }
    }

    /// `minimal_uncollected_subword(word)`.
    pub fn minimal_uncollected_subword(&self, word: &Word) -> Option<Vec<(u32, i64)>> {
        let a = &word.0;
        let re = &self.relative_order;
        for &(s, e) in a {
            let r = re[s as usize];
            if r != 0 && (e < 0 || e > r - 1) {
                return Some(vec![(s, e)]);
            }
        }
        for w in a.windows(2) {
            let ((s1, e1), (s2, e2)) = (w[0], w[1]);
            if s1 > s2 {
                return Some(vec![(s1, e1), (s2, if e2 > 0 { 1 } else { -1 })]);
            }
        }
        None
    }

    /// `subword_index(word, w)`: the first position of `w`, or `-1`.
    fn subword_index(word: &Word, w: &Word) -> (i64, i64) {
        let (n, l) = (word.len() as i64, w.len() as i64);
        for i in 0..=(n - l) {
            if word.subword(i, i + l, true).ok().as_ref() == Some(w) {
                return (i, i + l);
            }
        }
        (-1, -1)
    }

    /// `map_relation(w)`: the right-hand side of the conjugate relation
    /// for `x_i**e*x_j` with `i > j`.
    fn map_relation(&self, s1: u32, s2: u32) -> Result<Word> {
        let key = Word(vec![(s2, -1), (s1, 1), (s2, 1)]);
        Ok(self.rel(&key)?.clone().unwrap_or_default())
    }

    /// `collected_word(word)`: the collected form of a word.
    pub fn collected_word(&self, word: &Word) -> Result<Word> {
        let mut word = word.clone();
        while let Some(w) = self.minimal_uncollected_subword(&word) {
            let ww = Word(w.clone());
            let (low, high) = Self::subword_index(&word, &ww);
            if low == -1 {
                continue;
            }
            let (s1, e1) = w[0];
            if w.len() == 1 {
                let re = self.relative_order[s1 as usize];
                let q = e1.div_euclid(re);
                let r = e1 - q * re;
                let key = Word(vec![(s1, re)]);
                let by = match self.rel(&key)? {
                    Some(p) if !p.is_identity() => {
                        let (sym, exp) = p.0[0];
                        Some(Word(vec![(s1, r), (sym, q * exp)]))
                    }
                    _ => {
                        if r != 0 {
                            Some(Word(vec![(s1, r)]))
                        } else {
                            None
                        }
                    }
                };
                word = word.eliminate_nonempty_word(&ww, by.as_ref(), false, true);
            }
            if w.len() == 2 {
                let (s2, e2) = w[1];
                let g2 = Word::generator(s2);
                let rel = self.map_relation(s1, s2)?.pow(e1);
                let by = if e2 > 0 {
                    g2.mul(&rel)
                } else {
                    g2.inverse().mul(&rel)
                };
                word = word.substituted_word(low, high, &by)?;
            }
        }
        Ok(word)
    }

    /// The word of `l` (reversed, as SymPy multiplies it) in the free
    /// group.
    fn word_of(m: &[(Af, Word)], mut l: Vec<Af>) -> Result<Word> {
        l.reverse();
        let mut w = Word::identity();
        for g in &l {
            w = w.mul(&lookup(m, g)?);
        }
        Ok(w)
    }

    /// `pc_relators()`.
    fn pc_relators(&mut self) -> Result<()> {
        let m = perm_to_free(&self.pcgs);
        let pcgs: Vec<Af> = self.pcgs.iter().rev().cloned().collect();
        let mut series: Vec<PermGroup> = self.series.iter().rev().cloned().collect();
        let orders: Vec<i64> = self.relative_order.iter().rev().copied().collect();
        let mut collected: Vec<Af> = Vec::new();
        for (i, x) in pcgs.iter().enumerate() {
            let re = orders[i];
            let relation = lookup(&m, x)?.pow(re);
            let g = &mut series[i];
            let l = g.generator_product(&perm::pow(x, re), true)?;
            let word = self.collected_word(&Self::word_of(&m, l)?)?;
            self.insert(relation, (!word.is_identity()).then_some(word));
            collected.push(x.clone());
            if collected.len() > 1 {
                let conj = collected.last().unwrap().clone();
                let conjugator = lookup(&m, &conj)?;
                for cj in &collected[..collected.len() - 1] {
                    let conjugated = lookup(&m, cj)?;
                    let relation = conjugator.inverse().mul(&conjugated).mul(&conjugator);
                    let gens = perm::mul(&perm::mul(&perm::invert(&conj), cj), &conj);
                    let l = series[i].generator_product(&gens, true)?;
                    let word = self.collected_word(&Self::word_of(&m, l)?)?;
                    self.insert(relation, (!word.is_identity()).then_some(word));
                }
            }
        }
        Ok(())
    }
}

/// `int(x)` of a relative order.
pub fn small(o: &BigInt) -> Result<i64> {
    o.to_i64()
        .ok_or_else(|| Error::value("relative order too large"))
}
