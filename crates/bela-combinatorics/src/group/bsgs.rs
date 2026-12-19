//! Utilities on bases and strong generating sets (SymPy's
//! `combinatorics/util.py`): distributing generators over the basic
//! stabilizers, sifting (`_strip`), the basic orbits and transversals of
//! a BSGS, removing redundant strong generators.

use super::dict::{Slps, Transversal};
use super::orbits;
use crate::perm::{self, Af};

/// `_base_ordering(base, degree)`: the base points first, in order, then
/// the other points.
pub fn base_ordering(base: &[usize], degree: usize) -> Vec<usize> {
    let mut ordering = vec![0; degree];
    for (i, &b) in base.iter().enumerate() {
        ordering[b] = i;
    }
    let mut current = base.len();
    for (i, o) in ordering.iter_mut().enumerate() {
        if !base.contains(&i) {
            *o = current;
            current += 1;
        }
    }
    ordering
}

/// `_check_cycles_alt_sym(perm)`: whether the permutation has a cycle of
/// prime length `p` with `n/2 < p < n - 2`.
pub fn check_cycles_alt_sym(af: &[usize]) -> bool {
    let n = af.len();
    let mut total_len = 0;
    let mut used = vec![false; n];
    for i in 0..n / 2 {
        if !used[i] && (i as i64) < (n / 2) as i64 - total_len as i64 {
            let mut current_len = 1;
            used[i] = true;
            let mut j = i;
            while af[j] != i {
                current_len += 1;
                j = af[j];
                used[j] = true;
            }
            total_len += current_len;
            if current_len > n / 2
                && current_len + 2 < n
                && bela_ntheory::primetest::isprime_u64(current_len as u64)
            {
                return true;
            }
        }
    }
    false
}

/// `_distribute_gens_by_base(base, gens)`: the generators of each basic
/// stabilizer (the identity of `degree` where none fixes the base so far).
pub fn distribute_gens_by_base(base: &[usize], gens: &[Af], degree: usize) -> Vec<Vec<Af>> {
    let base_len = base.len();
    let mut stabs: Vec<Vec<Af>> = vec![Vec::new(); base_len];
    let mut max_stab_index = 0;
    for gn in gens {
        let mut j = 0;
        while j + 1 < base_len && gn[base[j]] == base[j] {
            j += 1;
        }
        max_stab_index = max_stab_index.max(j);
        for s in stabs.iter_mut().take(j + 1) {
            s.push(gn.clone());
        }
    }
    for s in stabs.iter_mut().skip(max_stab_index + 1) {
        s.push(perm::identity(degree));
    }
    stabs
}

/// The degree of a distribution: the size of its first generator.
pub fn distr_degree(distr: &[Vec<Af>]) -> usize {
    distr.first().and_then(|g| g.first()).map_or(0, |g| g.len())
}

/// `_orbits_transversals_from_bsgs(base, strong_gens_distr, slp=True)`:
/// the basic orbits (transversal keys), transversals and their words.
pub fn orbits_transversals_from_bsgs(
    base: &[usize],
    distr: &[Vec<Af>],
) -> (Vec<Vec<usize>>, Vec<Transversal>, Vec<Slps>) {
    let degree = distr_degree(distr);
    let mut orbs = Vec::with_capacity(base.len());
    let mut trs = Vec::with_capacity(base.len());
    let mut slps = Vec::with_capacity(base.len());
    for (i, &b) in base.iter().enumerate() {
        let (t, s) = transversal(degree, &distr[i], b);
        orbs.push(t.keys().copied().collect());
        trs.push(t);
        slps.push(s);
    }
    (orbs, trs, slps)
}

/// `dict(_orbit_transversal(degree, gens, alpha, pairs=True, slp=True))`.
pub fn transversal(degree: usize, gens: &[Af], alpha: usize) -> (Transversal, Slps) {
    let mut t = Transversal::new();
    let mut s = Slps::new();
    for (p, u, w) in orbits::orbit_transversal(degree, gens, alpha) {
        t.insert(p, u);
        s.insert(p, w);
    }
    (t, s)
}

/// `_strip(g, base, orbits, transversals)`: the sifted element and the
/// level where sifting stopped (`base.len() + 1` if it went through).
pub fn strip(g: &[usize], base: &[usize], transversals: &[Transversal]) -> (Af, usize) {
    let mut h = g.to_vec();
    for (i, &b) in base.iter().enumerate() {
        let beta = h[b];
        if beta == b {
            continue;
        }
        let Some(u) = transversals[i].get(&beta) else {
            return (h, i + 1);
        };
        h = perm::rmul(&perm::invert(u), &h);
    }
    (h, base.len() + 1)
}

/// `_strong_gens_from_distr`: the union of the generators of the first
/// two levels, in order. (SymPy extends the first level's list in place;
/// callers that see that pass a copy of it back.)
pub fn strong_gens_from_distr(distr: &[Vec<Af>]) -> Vec<Af> {
    let mut result = distr[0].clone();
    if distr.len() > 1 {
        for g in &distr[1] {
            if !result.contains(g) {
                result.push(g.clone());
            }
        }
    }
    result
}

fn same_set(a: &[usize], b: &[usize]) -> bool {
    let mut a = a.to_vec();
    let mut b = b.to_vec();
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

/// `_remove_gens(base, strong_gens)`: drop strong generators not needed
/// for the basic orbits.
pub fn remove_gens(
    base: &[usize],
    strong_gens: &[Af],
    basic_orbits: Option<&[Vec<usize>]>,
    distr: Option<Vec<Vec<Af>>>,
) -> Vec<Af> {
    let degree = strong_gens[0].len();
    let mut distr = distr.unwrap_or_else(|| distribute_gens_by_base(base, strong_gens, degree));
    let orbs: Vec<Vec<usize>> = match basic_orbits {
        Some(o) => o.to_vec(),
        None => (0..base.len())
            .map(|i| orbits::orbit(degree, &distr[i], base[i]))
            .collect(),
    };
    distr.push(Vec::new());
    let mut res = strong_gens.to_vec();
    for i in (0..base.len()).rev() {
        let mut gens_copy = distr[i].clone();
        for gn in &distr[i] {
            if !distr[i + 1].contains(gn) {
                let mut temp = gens_copy.clone();
                if let Some(p) = temp.iter().position(|g| g == gn) {
                    temp.remove(p);
                }
                if temp.is_empty() {
                    continue;
                }
                let o = orbits::orbit(degree, &temp, base[i]);
                if same_set(&o, &orbs[i]) {
                    if let Some(p) = gens_copy.iter().position(|g| g == gn) {
                        gens_copy.remove(p);
                    }
                    if let Some(p) = res.iter().position(|g| g == gn) {
                        res.remove(p);
                    }
                }
            }
        }
    }
    res
}
