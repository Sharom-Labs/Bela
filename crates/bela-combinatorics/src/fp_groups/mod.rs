//! Finitely presented groups (SymPy's `fp_groups.py`): the order of a
//! presentation (here), low index subgroups ([`low_index`]),
//! Reidemeister-Schreier presentations ([`reidemeister`]), simplified
//! presentations ([`simplify`]) and membership in subgroups
//! ([`subgroup`]).

pub mod low_index;
pub mod presentation;
pub mod reidemeister;
pub mod simplify;
pub mod strong_presentation;
pub mod subgroup;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, Zero as _};

use crate::coset_table::CosetTable;
use crate::coset_table::enumerate::Draft;
use crate::free_groups::Word;
use crate::{Error, ErrorKind, Rand, Result};

/// The default bound on the number of cosets.
pub const COSET_TABLE_MAX_LIMIT: usize = 4096000;

/// The bound on the cosets [`Presentation::order`] enumerates, and on the
/// subgroups inside subgroups it follows.
const ORDER_COSET_LIMIT: usize = 512_000;
const ORDER_DEPTH: usize = 6;

/// The message of the error when these bounds are reached.
pub const ORDER_UNKNOWN: &str =
    "the order of the group could not be determined within the limit on the cosets";

/// The order of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Finite(BigInt),
    Infinite,
}

/// A presentation: the number of generators, the relators, and the
/// generators' names (for the Schreier generators of subgroups).
#[derive(Clone, Debug)]
pub struct Presentation {
    pub ngens: usize,
    pub relators: Vec<Word>,
    pub names: Vec<String>,
}

/// The rank of an integer matrix (over the rationals).
#[allow(clippy::needless_range_loop)]
fn rank(mut m: Vec<Vec<BigInt>>) -> usize {
    let rows = m.len();
    let cols = m.first().map_or(0, |r| r.len());
    let mut r = 0;
    for c in 0..cols {
        let Some(p) = (r..rows).find(|&i| !m[i][c].is_zero()) else {
            continue;
        };
        m.swap(r, p);
        for i in r + 1..rows {
            if !m[i][c].is_zero() {
                let (a, b) = (m[r][c].clone(), m[i][c].clone());
                for k in 0..cols {
                    let v = &m[i][k] * &a - &m[r][k] * &b;
                    m[i][k] = v;
                }
            }
        }
        r += 1;
        if r == rows {
            break;
        }
    }
    r
}

impl Presentation {
    pub fn new(ngens: usize, relators: Vec<Word>, names: Vec<String>) -> Presentation {
        Presentation {
            ngens,
            relators,
            names,
        }
    }

    fn generators(&self) -> Vec<Word> {
        (0..self.ngens as u32).map(Word::generator).collect()
    }

    /// `coset_enumeration(H, max_cosets, draft, incomplete)` (relator
    /// based), compressed if complete.
    pub fn coset_enumeration(
        &self,
        h: &[Word],
        max_cosets: usize,
        draft: Option<&CosetTable>,
        incomplete: bool,
    ) -> Result<CosetTable> {
        let mut c = CosetTable::new(self.ngens, self.relators.clone(), h.to_vec(), max_cosets);
        let d = draft.map(|d| Draft {
            table: d.table.clone(),
            p: d.p.clone(),
            deduction_stack: d.deduction_stack.clone(),
        });
        c.enumerate_r(d, incomplete, false)?;
        if c.is_complete() {
            c.compress()?;
        }
        Ok(c)
    }

    /// `_is_infinite()`: `true` when the abelianization shows it, `false`
    /// (SymPy's `None`) when undecided.
    pub fn is_infinite(&self) -> bool {
        let mut used: Vec<u32> = Vec::new();
        for r in &self.relators {
            used.extend(r.contains_generators());
        }
        if (0..self.ngens as u32).any(|g| !used.contains(&g)) {
            return true;
        }
        let gens = self.generators();
        let m: Vec<Vec<BigInt>> = self
            .relators
            .iter()
            .map(|r| {
                gens.iter()
                    .map(|g| BigInt::from(r.exponent_sum(g).unwrap_or(0)))
                    .collect()
            })
            .collect();
        // The abelianization is Z^ngens modulo the relators: infinite when
        // they do not span, in particular with fewer relators than generators.
        rank(m) < self.ngens
    }

    /// `most_frequent_generator()`.
    pub fn most_frequent_generator(&self) -> Word {
        let gens = self.generators();
        let freqs: Vec<i64> = gens
            .iter()
            .map(|g| {
                self.relators
                    .iter()
                    .map(|r| r.generator_count(g).unwrap_or(0))
                    .sum()
            })
            .collect();
        let max = freqs.iter().max().copied().unwrap_or(0);
        gens[freqs.iter().position(|&f| f == max).unwrap_or(0)].clone()
    }

    /// `random()`: a product of 2 or 3 random generators or inverses
    /// (from Python's `random` module, as SymPy's).
    pub fn random(&self, rng: &mut dyn Rand) -> Result<Word> {
        let gens = self.generators();
        let mut r = Word::identity();
        let k = 2 + rng.below(2)?;
        for _ in 0..k {
            let g = &gens[rng.below(gens.len())?];
            let e = [1, -1][rng.below(2)?];
            r = r.mul(&g.pow(e));
        }
        Ok(r)
    }

    /// `_finite_index_subgroup()`: subgroup generators and a complete
    /// coset table of them, if found.
    pub fn finite_index_subgroup(
        &self,
        rng: &mut dyn Rand,
    ) -> Result<Option<(Vec<Word>, CosetTable)>> {
        let top = self.most_frequent_generator();
        let gens = self.generators();
        let mut rels = gens.clone();
        rels.extend(self.relators.iter().cloned());
        let s: Vec<Word> = if gens.len() == 2 {
            let mut s = vec![top.clone()];
            s.extend(gens.iter().filter(|g| **g != top).cloned());
            s
        } else {
            let mut rand = Word::identity();
            let mut i = 0;
            while (rels.contains(&rand) || rels.contains(&rand.inverse()) || rand.is_identity())
                && i < 10
            {
                rand = self.random(rng)?;
                i += 1;
            }
            let mut s = vec![top.clone(), rand];
            s.extend(gens.iter().filter(|g| **g != top).cloned());
            s
        };
        let mid = s.len().div_ceil(2);
        let (half1, half2) = (s[..mid].to_vec(), s[mid..].to_vec());
        let (mut d1, mut d2): (Option<CosetTable>, Option<CosetTable>) = (None, None);
        let mut m = 200usize;
        let max = COSET_TABLE_MAX_LIMIT;
        while (m as f64) / 2.0 < max as f64 {
            m = m.min(max);
            let c1 = self.coset_enumeration(&half1, m, d1.as_ref(), true)?;
            if c1.is_complete() {
                let mut c = c1;
                c.compress()?;
                return Ok(Some((half1, c)));
            }
            d1 = Some(c1);
            let c2 = self.coset_enumeration(&half2, m, d2.as_ref(), true)?;
            if c2.is_complete() {
                let mut c = c2;
                c.compress()?;
                return Ok(Some((half2, c)));
            }
            d2 = Some(c2);
            m *= 2;
        }
        Ok(None)
    }

    /// The presentation of the subgroup generated by `gens` from a
    /// complete table of it (`subgroup(gens, C=C)`).
    pub fn subgroup(&self, c: &mut CosetTable) -> Result<Presentation> {
        let p = reidemeister::reidemeister_presentation(c, &self.names)?;
        let names: Vec<String> = p
            .gens
            .iter()
            .map(|&i| p.names[i as usize].clone())
            .collect();
        let rels = if names.is_empty() {
            Vec::new()
        } else {
            p.rels.iter().map(|r| reindex(r, &p.gens)).collect()
        };
        Ok(Presentation::new(names.len(), rels, names))
    }

    /// The order of the abelianization: the product of the pivots of the
    /// exponent sums, brought to echelon form by integer row operations.
    fn abelianization_order(&self) -> Order {
        let gens = self.generators();
        let mut m: Vec<Vec<BigInt>> = self
            .relators
            .iter()
            .map(|r| {
                gens.iter()
                    .map(|g| BigInt::from(r.exponent_sum(g).unwrap_or(0)))
                    .collect()
            })
            .collect();
        let mut order = BigInt::from(1);
        for c in 0..self.ngens {
            // Euclid's algorithm on the column, until one entry is left.
            loop {
                let Some(p) = (c..m.len())
                    .filter(|&i| !m[i][c].is_zero())
                    .min_by_key(|&i| m[i][c].abs())
                else {
                    return Order::Infinite;
                };
                m.swap(c, p);
                let pivot = m[c].clone();
                let mut done = true;
                for row in &mut m[c + 1..] {
                    let q = row[c].div_floor(&pivot[c]);
                    if !q.is_zero() {
                        for (x, y) in row.iter_mut().zip(&pivot) {
                            *x -= &q * y;
                        }
                    }
                    done &= row[c].is_zero();
                }
                if done {
                    break;
                }
            }
            order *= m[c][c].abs();
        }
        Order::Finite(order)
    }

    /// `order()` (without the cache of a known coset table). The order of a
    /// presentation is undecidable in general, so the search ends with an
    /// error at a limit on the cosets.
    pub fn order(&self) -> Result<Order> {
        self.order_within(ORDER_COSET_LIMIT, ORDER_DEPTH)
    }

    fn order_within(&self, limit: usize, depth: usize) -> Result<Order> {
        if self.ngens == 0 {
            return Ok(Order::Finite(BigInt::from(1)));
        }
        let abelian = self.abelianization_order();
        if self.ngens == 1 || abelian == Order::Infinite {
            return Ok(abelian);
        }
        let top = self.most_frequent_generator();
        let mut gens = vec![top.clone()];
        gens.extend(self.generators().into_iter().filter(|g| *g != top));
        let (half1, half2) = gens.split_at(gens.len().div_ceil(2));
        let mut m = limit.min(1000);
        let mut first = true;
        loop {
            let c = self.coset_enumeration(&[], m, None, true)?;
            if c.is_complete() {
                return Ok(Order::Finite(BigInt::from(c.table.len())));
            }
            for half in [half1, half2] {
                let mut c = self.coset_enumeration(half, m, None, true)?;
                if !c.is_complete() {
                    continue;
                }
                let index = BigInt::from(c.table.len());
                let sub = self.subgroup(&mut c)?;
                let order = if half.len() == 1 {
                    // A cyclic group is its own abelianization, however
                    // many generators its presentation has.
                    sub.abelianization_order()
                } else if index > BigInt::from(1) && depth > 0 {
                    match sub.order_within(m, depth - 1) {
                        Ok(order) => order,
                        Err(e) if e.message == ORDER_UNKNOWN => continue,
                        Err(e) => return Err(e),
                    }
                } else {
                    // The whole group again: no progress.
                    continue;
                };
                return Ok(match order {
                    Order::Finite(o) => Order::Finite(index * o),
                    Order::Infinite => Order::Infinite,
                });
            }
            if first && self.has_infinite_low_index_subgroup()? {
                return Ok(Order::Infinite);
            }
            first = false;
            if m >= limit {
                return Err(Error {
                    kind: ErrorKind::NotImplemented,
                    message: ORDER_UNKNOWN.into(),
                });
            }
            m = (m * 8).min(limit);
        }
    }

    /// Whether a subgroup of small index has an infinite abelianization,
    /// which proves that the group is infinite.
    fn has_infinite_low_index_subgroup(&self) -> Result<bool> {
        let index = match self.ngens {
            2 => 6,
            3 => 4,
            4 => 3,
            _ => 2,
        };
        for mut c in low_index::low_index_subgroups(
            self.ngens,
            &self.relators,
            index,
            &[],
            COSET_TABLE_MAX_LIMIT,
        )? {
            c.compress()?;
            if self.subgroup(&mut c)?.abelianization_order() == Order::Infinite {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// A word in the generators `gens[i]` of a bigger group, renumbered as
/// generator `i`.
pub fn reindex(w: &Word, gens: &[u32]) -> Word {
    Word(
        w.0.iter()
            .map(|&(g, e)| (gens.iter().position(|&x| x == g).unwrap_or(0) as u32, e))
            .collect(),
    )
}
