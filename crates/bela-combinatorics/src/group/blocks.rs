//! Block systems of transitive groups: `minimal_block` (union-find over
//! the points), `minimal_blocks` and `is_primitive`.

use super::{PermGroup, orbits};
use crate::perm::Af;
use crate::pyset::IntSet;
use crate::{Rand, Result};

fn find(num: usize, parents: &mut [usize]) -> usize {
    let (mut rep, mut parent) = (num, parents[num]);
    while parent != rep {
        rep = parent;
        parent = parents[rep];
    }
    let (mut temp, mut parent) = (num, parents[num]);
    while parent != rep {
        parents[temp] = rep;
        temp = parent;
        parent = parents[temp];
    }
    rep
}

impl PermGroup {
    fn union_merge(
        &mut self,
        first: usize,
        second: usize,
        ranks: &mut [usize],
        parents: &mut [usize],
        not_rep: &mut Vec<usize>,
    ) -> i64 {
        let r1 = find(first, parents);
        let r2 = find(second, parents);
        if r1 == r2 {
            return 0;
        }
        let (n1, n2) = if ranks[r1] >= ranks[r2] {
            (r1, r2)
        } else {
            (r2, r1)
        };
        let total = ranks[n1] + ranks[n2];
        if total > self.max_div() {
            return -1;
        }
        parents[n2] = n1;
        ranks[n1] = total;
        not_rep.push(n2);
        1
    }

    /// `minimal_block(points)`: the minimal block system with the points
    /// in one block (`None` for an intransitive group).
    pub fn minimal_block(&mut self, points: &[usize]) -> Option<Vec<usize>> {
        if !self.is_transitive(true) {
            return None;
        }
        let n = self.degree;
        let gens = self.gens.clone();
        let mut parents: Vec<usize> = (0..n).collect();
        let mut ranks = vec![1usize; n];
        let mut not_rep: Vec<usize> = Vec::new();
        let k = points.len();
        if k == 0 {
            return Some(parents);
        }
        if k > self.max_div() {
            return Some(vec![0; n]);
        }
        for i in 0..k.saturating_sub(1) {
            parents[points[i + 1]] = points[0];
            not_rep.push(points[i + 1]);
        }
        ranks[points[0]] = k;
        let mut i = 0;
        let mut len_not_rep = k as i64 - 1;
        while (i as i64) < len_not_rep {
            let gamma = not_rep[i];
            i += 1;
            for g in &gens {
                let delta = find(gamma, &mut parents);
                let t =
                    self.union_merge(g[gamma], g[delta], &mut ranks, &mut parents, &mut not_rep);
                if t == -1 {
                    return Some(vec![0; n]);
                }
                len_not_rep += t;
            }
        }
        for i in 0..n {
            find(i, &mut parents);
        }
        let mut new_reps: Vec<Option<usize>> = vec![None; n];
        Some(
            parents
                .iter()
                .enumerate()
                .map(|(i, &r)| *new_reps[r].get_or_insert(i))
                .collect(),
        )
    }

    /// The orbits of a point stabilizer of 0: random generators of it
    /// (`randomized`) or its Schreier generators.
    fn stab0_orbits(&mut self, randomized: bool, rng: &mut dyn Rand) -> Result<Vec<Vec<usize>>> {
        let gens: Vec<Af> = if randomized {
            let v = orbits::schreier_vector(self.degree, &self.gens, 0);
            let mut g = Vec::new();
            for _ in 0..self.gens.len() {
                g.push(self.random_stab(0, Some(&v), None, rng)?);
            }
            PermGroup::normalize_gens(g, true, None)
        } else {
            PermGroup::normalize_gens(orbits::stabilizer(self.degree, &self.gens, 0), true, None)
        };
        let degree = gens[0].len();
        Ok(orbits::orbits(degree, &gens))
    }

    /// `is_primitive(randomized)`.
    pub fn is_primitive(&mut self, randomized: bool, rng: &mut dyn Rand) -> Result<bool> {
        if let Some(p) = self.is_primitive {
            return Ok(p);
        }
        if !self.is_transitive(true) {
            return Ok(false);
        }
        if self.degree == 0 {
            return Ok(true);
        }
        for orb in self.stab0_orbits(randomized, rng)? {
            let x = IntSet::from_ints(orb).pop().unwrap();
            if x != 0
                && self
                    .minimal_block(&[0, x])
                    .is_some_and(|b| b.iter().any(|&e| e != 0))
            {
                self.is_primitive = Some(false);
                return Ok(false);
            }
        }
        self.is_primitive = Some(true);
        Ok(true)
    }

    /// `minimal_blocks(randomized)` (`None` for an intransitive group).
    pub fn minimal_blocks(
        &mut self,
        randomized: bool,
        rng: &mut dyn Rand,
    ) -> Result<Option<Vec<Vec<usize>>>> {
        if !self.is_transitive(true) {
            return Ok(None);
        }
        if self.degree == 0 {
            return Ok(Some(vec![]));
        }
        let mut blocks: Vec<Vec<usize>> = Vec::new();
        let mut num_blocks: Vec<Vec<usize>> = Vec::new();
        let mut rep_blocks: Vec<Vec<usize>> = Vec::new();
        for orb in self.stab0_orbits(randomized, rng)? {
            let x = IntSet::from_ints(orb).pop().unwrap();
            if x == 0 {
                continue;
            }
            let block = self.minimal_block(&[0, x]).unwrap();
            let num_block = number_blocks(&block);
            let rep: Vec<usize> = (0..self.degree).filter(|&j| num_block[j] == 0).collect();
            let mut minimal = true;
            let mut remove = vec![false; blocks.len()];
            for (i, r) in rep_blocks.iter().enumerate() {
                if r.len() > rep.len() && rep.iter().all(|x| r.contains(x)) {
                    remove[i] = true;
                } else if r.len() < rep.len() && r.iter().all(|x| rep.contains(x)) {
                    minimal = false;
                    break;
                }
            }
            let keep = |v: Vec<Vec<usize>>| -> Vec<Vec<usize>> {
                v.into_iter()
                    .enumerate()
                    .filter(|(i, _)| !remove[*i])
                    .map(|e| e.1)
                    .collect()
            };
            blocks = keep(blocks);
            num_blocks = keep(num_blocks);
            rep_blocks = keep(rep_blocks);
            if minimal && !num_blocks.contains(&num_block) {
                blocks.push(block);
                num_blocks.push(num_block);
                rep_blocks.push(rep);
            }
        }
        Ok(Some(blocks))
    }
}

/// The blocks numbered in order of first appearance.
fn number_blocks(blocks: &[usize]) -> Vec<usize> {
    let mut seen: Vec<(usize, usize)> = Vec::new();
    blocks
        .iter()
        .map(|b| match seen.iter().find(|e| e.0 == *b) {
            Some(e) => e.1,
            None => {
                let m = seen.len();
                seen.push((*b, m));
                m
            }
        })
        .collect()
}
