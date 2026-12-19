//! Brute-force checks of the group algorithms (SymPy's
//! `combinatorics/testutil.py`): naive centralizers, BSGS verification,
//! centralizers and normal closures checked against all elements.

use std::collections::HashSet;

use crate::group::series::group;
use crate::group::{PermGroup, bsgs};
use crate::perm::{self, Af};
use crate::{Rand, Result};

/// `_cmp_perm_lists(first, second)`: equal as sets.
pub fn cmp_perm_lists(first: &[Af], second: &[Af]) -> bool {
    let a: HashSet<&Af> = first.iter().collect();
    let b: HashSet<&Af> = second.iter().collect();
    a == b
}

/// `_naive_list_centralizer(self, other)`: the elements of `g` that
/// commute with the generators `other`.
pub fn naive_list_centralizer(g: &mut PermGroup, other: &[Af]) -> Vec<Af> {
    g.generate_dimino()
        .into_iter()
        .filter(|x| other.iter().all(|o| perm::commutes_with(x, o)))
        .collect()
}

/// `_verify_bsgs(group, base, gens)`.
pub fn verify_bsgs(g: &PermGroup, base: &[usize], gens: &[Af]) -> bool {
    let degree = gens.first().map_or(g.degree, |x| x.len());
    let distr = bsgs::distribute_gens_by_base(base, gens, degree);
    let mut current = g.clone();
    for (i, &b) in base.iter().enumerate() {
        let mut candidate = group(distr[i].clone());
        if current.order() != candidate.order() {
            return false;
        }
        current = group(crate::group::orbits::stabilizer(
            current.degree,
            &current.gens,
            b,
        ));
    }
    current.order() == 1.into()
}

/// `_verify_centralizer(group, arg, centr)`, `arg` as its generators.
pub fn verify_centralizer(
    g: &mut PermGroup,
    arg: &mut PermGroup,
    centr: Option<PermGroup>,
) -> Result<bool> {
    let mut centr = match centr {
        Some(c) => c,
        None => g.centralizer(arg)?.unwrap_or_else(|| g.clone()),
    };
    let found = centr.generate_dimino();
    let naive = naive_list_centralizer(g, &arg.gens);
    Ok(cmp_perm_lists(&found, &naive))
}

/// `_verify_normal_closure(group, arg, closure)`, `arg` as its
/// generators.
pub fn verify_normal_closure(
    g: &mut PermGroup,
    arg: &[Af],
    closure: Option<PermGroup>,
    rng: &mut dyn Rand,
) -> Result<bool> {
    let mut closure = match closure {
        Some(c) => c,
        None => g.normal_closure_of(arg.to_vec(), rng)?,
    };
    let mut conjugates: Vec<Af> = Vec::new();
    let mut seen: HashSet<Af> = HashSet::new();
    for el in g.generate_dimino() {
        for gn in arg {
            let c = perm::conjugate(gn, &el);
            if seen.insert(c.clone()) {
                conjugates.push(c);
            }
        }
    }
    let mut naive = group(conjugates);
    closure.is_subgroup(&mut naive, true)
}
