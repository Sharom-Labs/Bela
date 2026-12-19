//! Swapping two neighbouring base points of a BSGS (`baseswap`, [1]
//! Holt, Section 4.4.7), deterministic or randomized.

use super::series::group;
use super::{PermGroup, bsgs, orbits};
use crate::perm::{self, Af};
use crate::pyset::IntSet;
use crate::{Error, Rand, Result};

fn orbit_set(degree: usize, gens: &[Af], alpha: usize) -> IntSet {
    IntSet::from_ints(orbits::orbit(degree, gens, alpha))
}

impl PermGroup {
    /// `baseswap(base, strong_gens, pos, randomized)`: the base with
    /// `base[pos]` and `base[pos + 1]` swapped and a strong generating
    /// set for it.
    pub fn baseswap(
        &mut self,
        base: &[usize],
        strong_gens: &[Af],
        pos: usize,
        randomized: bool,
        rng: &mut dyn Rand,
    ) -> Result<(Vec<usize>, Vec<Af>)> {
        let degree = self.degree;
        let distr = bsgs::distribute_gens_by_base(base, strong_gens, strong_gens[0].len());
        let (basic_orbits, transversals, _) = bsgs::orbits_transversals_from_bsgs(base, &distr);
        let base_len = base.len();
        if pos + 1 >= base_len {
            return Err(Error {
                kind: crate::ErrorKind::Index,
                message: "list index out of range".into(),
            });
        }
        let size = basic_orbits[pos].len() * basic_orbits[pos + 1].len()
            / orbits::orbit(degree, &distr[pos], base[pos + 1]).len();
        let mut t: Vec<Af> = if pos + 2 > base_len - 1 {
            Vec::new()
        } else {
            distr[pos + 2].clone()
        };
        if randomized {
            let mut stab = group(distr[pos].clone());
            let sv = orbits::schreier_vector(stab.degree, &stab.gens, base[pos + 1]);
            while orbits::orbit(degree, &t, base[pos]).len() != size {
                let new = stab.random_stab(base[pos + 1], Some(&sv), None, rng)?;
                t.push(new);
            }
        } else {
            let mut gamma_set = IntSet::from_ints(basic_orbits[pos].iter().copied());
            gamma_set.remove_int(base[pos]);
            gamma_set.remove_int(base[pos + 1]);
            while orbits::orbit(degree, &t, base[pos]).len() != size {
                let gamma = *gamma_set
                    .iter()
                    .next()
                    .ok_or_else(|| Error::value("StopIteration"))?;
                let x = transversals[pos].get(&gamma).unwrap();
                let temp = x.iter().position(|&v| v == base[pos + 1]).unwrap();
                if !basic_orbits[pos + 1].contains(&temp) {
                    gamma_set = gamma_set.difference(&orbit_set(degree, &t, gamma));
                } else {
                    let y = transversals[pos + 1].get(&temp).unwrap();
                    let el = perm::rmul(x, y);
                    if !orbits::orbit(degree, &t, base[pos]).contains(&el[base[pos]]) {
                        t.push(el);
                        gamma_set = gamma_set.difference(&orbit_set(degree, &t, base[pos]));
                    }
                }
            }
        }
        let mut new_distr = distr.clone();
        new_distr[pos + 1] = t.clone();
        let mut base_new = base.to_vec();
        base_new.swap(pos, pos + 1);
        let mut sg = bsgs::strong_gens_from_distr(&new_distr);
        for g in t {
            if !sg.contains(&g) {
                sg.push(g);
            }
        }
        Ok((base_new, sg))
    }
}
