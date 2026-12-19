//! The incremental Schreier-Sims algorithm (SymPy's
//! `schreier_sims_incremental`), with the straight-line programs that
//! express each new strong generator in the old ones, and the group's
//! cached BSGS (`_schreier_sims`, `base`, `strong_gens`, ...).

use super::PermGroup;
use super::bsgs;
use super::dict::{OrdDict, Slps, Transversal};
use crate::perm::{self, Af};

/// A letter of a straight-line program: a generator of the `i`-th basic
/// stabilizer, or its inverse.
#[derive(Clone, Copy, Debug)]
enum Letter {
    Gen(usize, usize),
    Inv(usize, usize),
}

/// A base, a strong generating set on it, and for each strong generator
/// not among the given ones, its expression in the generators.
pub struct Bsgs {
    pub base: Vec<usize>,
    pub strong_gens: Vec<Af>,
    pub slp: OrdDict<Af, Vec<Af>>,
}

/// `_strip_af(h, base, orbits, transversals, j, slp, slps)`: `None` when
/// `h` sifts to the identity through a transversal element equal to it.
fn strip_af(
    mut h: Af,
    base: &[usize],
    transversals: &[Transversal],
    j: usize,
    slp: &mut Vec<Letter>,
    slps: &[Slps],
) -> (Option<Af>, usize) {
    let base_len = base.len();
    for i in j + 1..base_len {
        let beta = h[base[i]];
        if beta == base[i] {
            continue;
        }
        let Some(u) = transversals[i].get(&beta) else {
            return (Some(h), i + 1);
        };
        if h == *u {
            return (None, base_len + 1);
        }
        h = perm::rmul(&perm::invert(u), &h);
        let mut pre: Vec<Letter> = slps[i]
            .get(&beta)
            .unwrap()
            .iter()
            .rev()
            .map(|&g| Letter::Inv(i, g))
            .collect();
        pre.append(slp);
        *slp = pre;
    }
    (Some(h), base_len + 1)
}

/// `schreier_sims_incremental(base, gens, slp_dict=True)`.
pub fn schreier_sims_incremental(degree: usize, base: &[usize], gens: &[Af]) -> Bsgs {
    if gens.len() == 1 && perm::is_identity(&gens[0]) {
        let mut slp = OrdDict::new();
        slp.insert(gens[0].clone(), vec![gens[0].clone()]);
        return Bsgs {
            base: base.to_vec(),
            strong_gens: gens.to_vec(),
            slp,
        };
    }
    let mut base = base.to_vec();
    let gens: Vec<Af> = gens
        .iter()
        .filter(|g| !perm::is_identity(g))
        .cloned()
        .collect();
    for g in &gens {
        if base.iter().all(|&x| g[x] == x) {
            let new = (0..degree).find(|&p| g[p] != p).unwrap();
            base.push(new);
        }
    }
    let mut distr = bsgs::distribute_gens_by_base(&base, &gens, degree);
    let mut new_gens: Vec<(Af, Vec<Letter>)> = Vec::new();
    let mut transversals: Vec<Transversal> = Vec::new();
    let mut slps: Vec<Slps> = Vec::new();
    for (i, &b) in base.iter().enumerate() {
        let (t, s) = bsgs::transversal(degree, &distr[i], b);
        transversals.push(t);
        slps.push(s);
    }
    let mut base_len = base.len();
    let mut i = base_len as isize - 1;
    while i >= 0 {
        let iu = i as usize;
        let mut restart = None;
        let mut db: Vec<Option<Af>> = vec![None; degree];
        let items: Vec<(usize, Af)> = transversals[iu].items().to_vec();
        'search: for (beta, u_beta) in &items {
            for (j, gn) in distr[iu].clone().iter().enumerate() {
                let gb = gn[*beta];
                let u1 = transversals[iu].get(&gb).unwrap().clone();
                let g1 = perm::rmul(gn, u_beta);
                if g1 == u1 {
                    continue;
                }
                let mut slp: Vec<Letter> = vec![Letter::Gen(iu, j)];
                slp.extend(
                    slps[iu]
                        .get(beta)
                        .unwrap()
                        .iter()
                        .map(|&g| Letter::Gen(iu, g)),
                );
                let u1_inv = db[gb].get_or_insert_with(|| perm::invert(&u1)).clone();
                let schreier_gen = perm::rmul(&u1_inv, &g1);
                let mut pre: Vec<Letter> = slps[iu]
                    .get(&gb)
                    .unwrap()
                    .iter()
                    .rev()
                    .map(|&g| Letter::Inv(iu, g))
                    .collect();
                pre.append(&mut slp);
                let mut slp = pre;
                let (h, jj) = strip_af(schreier_gen, &base, &transversals, iu, &mut slp, &slps);
                let mut found = false;
                if jj <= base_len {
                    found = true;
                } else if let Some(h) = &h {
                    found = true;
                    let moved = (0..degree).find(|&p| h[p] != p).unwrap();
                    base.push(moved);
                    base_len += 1;
                    distr.push(Vec::new());
                }
                if found {
                    let h = h.unwrap();
                    new_gens.push((h.clone(), slp));
                    for l in iu + 1..jj {
                        distr[l].push(h.clone());
                        let (t, s) = bsgs::transversal(degree, &distr[l], base[l]);
                        if l < transversals.len() {
                            transversals[l] = t;
                            slps[l] = s;
                        } else {
                            transversals.push(t);
                            slps.push(s);
                        }
                    }
                    restart = Some(jj as isize - 1);
                    break 'search;
                }
            }
        }
        match restart {
            Some(r) => i = r,
            None => i -= 1,
        }
    }
    let mut strong_gens = gens.clone();
    let mut slp_dict: OrdDict<Af, Vec<Af>> = OrdDict::new();
    for (k, letters) in new_gens {
        strong_gens.push(k.clone());
        let word = letters
            .iter()
            .map(|l| match *l {
                Letter::Gen(i, g) => distr[i][g].clone(),
                Letter::Inv(i, g) => perm::invert(&distr[i][g]),
            })
            .collect();
        slp_dict.insert(k, word);
    }
    for g in &gens {
        slp_dict.insert(g.clone(), vec![g.clone()]);
    }
    Bsgs {
        base,
        strong_gens,
        slp: slp_dict,
    }
}

impl PermGroup {
    /// `_schreier_sims(base)`: compute and cache a BSGS (extending `base`).
    pub fn schreier_sims_with_base(&mut self, base: Option<&[usize]>) {
        let r = schreier_sims_incremental(self.degree, base.unwrap_or(&[]), &self.gens);
        self.base = r.base;
        self.strong_gens = r.strong_gens;
        self.strong_gens_slp = r.slp;
        if self.base.is_empty() {
            self.transversals = Vec::new();
            self.basic_orbits = Vec::new();
            return;
        }
        let distr = bsgs::distribute_gens_by_base(&self.base, &self.strong_gens, self.degree);
        let (orbs, trs, mut slps) = bsgs::orbits_transversals_from_bsgs(&self.base, &distr);
        for (i, slp) in slps.iter_mut().enumerate() {
            let gens = &distr[i];
            let rewritten: Slps = slp
                .items()
                .iter()
                .map(|(k, w)| {
                    let w2 = w
                        .iter()
                        .map(|&s| self.strong_gens.iter().position(|g| *g == gens[s]).unwrap())
                        .collect();
                    (*k, w2)
                })
                .collect();
            *slp = rewritten;
        }
        self.transversals = trs;
        self.basic_orbits = orbs
            .into_iter()
            .map(|mut o| {
                o.sort_unstable();
                o
            })
            .collect();
        self.transversal_slp = slps;
    }

    /// `schreier_sims()`: compute the BSGS unless already known.
    pub fn schreier_sims(&mut self) {
        if self.transversals.is_empty() {
            self.schreier_sims_with_base(None);
        }
    }

    /// `base`.
    pub fn base(&mut self) -> Vec<usize> {
        if self.base.is_empty() {
            self.schreier_sims();
        }
        self.base.clone()
    }

    /// `strong_gens`.
    pub fn strong_gens(&mut self) -> Vec<Af> {
        if self.strong_gens.is_empty() {
            self.schreier_sims();
        }
        self.strong_gens.clone()
    }

    /// `basic_orbits`.
    pub fn basic_orbits(&mut self) -> Vec<Vec<usize>> {
        if self.basic_orbits.is_empty() {
            self.schreier_sims();
        }
        self.basic_orbits.clone()
    }

    /// `basic_transversals`.
    pub fn basic_transversals(&mut self) -> Vec<Transversal> {
        if self.transversals.is_empty() {
            self.schreier_sims();
        }
        self.transversals.clone()
    }

    /// The generators of `basic_stabilizers`.
    pub fn basic_stabilizers(&mut self) -> Vec<Vec<Af>> {
        if self.transversals.is_empty() {
            self.schreier_sims();
        }
        if self.base.is_empty() {
            return Vec::new();
        }
        bsgs::distribute_gens_by_base(&self.base, &self.strong_gens, self.degree)
    }

    /// `schreier_sims_incremental(base, gens)` for this group.
    pub fn schreier_sims_incremental(&self, base: &[usize], gens: Option<&[Af]>) -> Bsgs {
        schreier_sims_incremental(self.degree, base, gens.unwrap_or(&self.gens))
    }
}
