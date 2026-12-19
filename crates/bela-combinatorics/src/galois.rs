//! The transitive subgroups of `S_n` for `n <= 6` (SymPy's
//! `combinatorics/galois.py`), as permutation groups with the properties
//! SymPy presets, and the search that found the representatives in `S_6`.

use std::collections::BTreeMap;

use num_bigint::BigInt;

use crate::group::PermGroup;
use crate::group::named::{
    alternating_group, cyclic_group, dihedral_group, set_alternating_properties,
    set_symmetric_properties, symmetric_group,
};
use crate::group::series::group;
use crate::perm::{self, Af};

fn p(cycles: &[&[i64]]) -> Af {
    let cs: Vec<Vec<i64>> = cycles.iter().map(|c| c.to_vec()).collect();
    perm::forms::from_cycles(&cs, Some(6)).unwrap()
}

fn p5(cycles: &[&[i64]]) -> Af {
    let cs: Vec<Vec<i64>> = cycles.iter().map(|c| c.to_vec()).collect();
    perm::forms::from_cycles(&cs, None).unwrap()
}

/// The group of the transitive subgroup named `name` (SymPy's enum value,
/// e.g. `"S4+"`, `"A4 x C2"`) of `S_n`.
pub fn transitive_subgroup(n: usize, name: &str) -> Option<PermGroup> {
    Some(match (n, name) {
        (1, "S1") => symmetric_group(1),
        (2, "S2") => symmetric_group(2),
        (3, "A3") => alternating_group(3),
        (3, "S3") => symmetric_group(3),
        (4, "C4") => cyclic_group(4),
        (4, "V") => group(vec![p5(&[&[0, 1], &[2, 3]]), p5(&[&[0, 2], &[1, 3]])]),
        (4, "D4") => dihedral_group(4),
        (4, "A4") => alternating_group(4),
        (4, "S4") => symmetric_group(4),
        (5, "C5") => cyclic_group(5),
        (5, "D5") => dihedral_group(5),
        (5, "M20") => {
            let mut g = group(vec![p5(&[&[0, 1, 2, 3, 4]]), p5(&[&[1, 2, 4, 3]])]);
            g.degree = 5;
            g.order = Some(BigInt::from(20));
            g.is_transitive = Some(true);
            g.is_sym = Some(false);
            g.is_alt = Some(false);
            g.is_cyclic = Some(false);
            g.is_dihedral = Some(false);
            g
        }
        (5, "A5") => alternating_group(5),
        (5, "S5") => symmetric_group(5),
        (6, "C6") => cyclic_group(6),
        (6, "S3") => {
            let mut g = group(vec![
                p(&[&[0, 1, 2], &[3, 4, 5]]),
                p(&[&[0, 3], &[2, 4], &[1, 5]]),
            ]);
            set_symmetric_properties(&mut g, 3, 6);
            g
        }
        (6, "D6") => dihedral_group(6),
        (6, "A4") => {
            let mut g = group(vec![
                p(&[&[0, 4, 5], &[1, 3, 2]]),
                p(&[&[0, 1, 2], &[3, 5, 4]]),
            ]);
            set_alternating_properties(&mut g, 4, 6);
            g
        }
        (6, "G18") => group(vec![
            p(&[&[0, 1, 2]]),
            p(&[&[3, 4, 5]]),
            p(&[&[0, 4], &[1, 5], &[2, 3]]),
        ]),
        (6, "A4 x C2") => group(vec![
            p(&[&[0, 4, 5], &[1, 3, 2]]),
            p(&[&[0, 1, 2], &[3, 5, 4]]),
            p(&[&[2, 4]]),
        ]),
        (6, "S4-") => {
            let mut g = group(vec![p(&[&[1, 4, 5, 3]]), p(&[&[0, 4], &[1, 5], &[2, 3]])]);
            set_symmetric_properties(&mut g, 4, 6);
            g
        }
        (6, "S4+") => {
            let mut g = group(vec![p(&[&[0, 2, 4, 1], &[3, 5]]), p(&[&[0, 3], &[4, 5]])]);
            set_symmetric_properties(&mut g, 4, 6);
            g
        }
        (6, "G36-") => group(vec![
            p(&[&[0, 1, 2]]),
            p(&[&[3, 4, 5]]),
            p(&[&[1, 2], &[3, 5]]),
            p(&[&[0, 4], &[1, 5], &[2, 3]]),
        ]),
        (6, "G36+") => group(vec![
            p(&[&[0, 1, 2]]),
            p(&[&[3, 4, 5]]),
            p(&[&[0, 5, 2, 3], &[1, 4]]),
        ]),
        (6, "S4 x C2") => group(vec![
            p(&[&[1, 4, 5, 3]]),
            p(&[&[0, 4], &[1, 5], &[2, 3]]),
            p(&[&[1, 4], &[3, 5]]),
        ]),
        (6, "PSL2(F5)") => {
            let mut g = group(vec![p(&[&[0, 4, 5], &[1, 3, 2]]), p(&[&[0, 4, 3, 1, 5]])]);
            set_alternating_properties(&mut g, 5, 6);
            g
        }
        (6, "G72") => group(vec![
            p(&[&[0, 1, 2]]),
            p(&[&[0, 4, 1, 3], &[2, 5]]),
            p(&[&[0, 3], &[1, 4], &[2, 5]]),
        ]),
        (6, "PGL2(F5)") => {
            let mut g = group(vec![
                p(&[&[0, 1, 2, 3, 4]]),
                p(&[&[0, 5], &[1, 2], &[3, 4]]),
            ]);
            set_symmetric_properties(&mut g, 5, 6);
            g
        }
        (6, "A6") => alternating_group(6),
        (6, "S6") => symmetric_group(6),
        _ => return None,
    })
}

/// The elements of a group by order, in `G.elements` order.
fn elts_by_order(g: &mut PermGroup) -> BTreeMap<BigInt, Vec<Af>> {
    let mut m: BTreeMap<BigInt, Vec<Af>> = BTreeMap::new();
    for x in g.elements() {
        m.entry(perm::stats::order(&x)).or_default().push(x);
    }
    m
}

fn order_profile(g: &mut PermGroup) -> BTreeMap<BigInt, usize> {
    elts_by_order(g)
        .into_iter()
        .map(|(k, v)| (k, v.len()))
        .collect()
}

struct Search {
    s6_by_order: BTreeMap<BigInt, Vec<Af>>,
    a6: PermGroup,
}

impl Search {
    fn search(
        &mut self,
        existing: &[Af],
        needed: &[BigInt],
        order: u64,
        alt: Option<bool>,
        profile: Option<&BTreeMap<BigInt, usize>>,
        anti_profile: Option<&BTreeMap<BigInt, usize>>,
    ) -> Option<PermGroup> {
        let lists: Vec<Vec<Af>> = needed
            .iter()
            .map(|n| self.s6_by_order.get(n).cloned().unwrap_or_default())
            .collect();
        if lists.iter().any(|l| l.is_empty()) {
            return None;
        }
        let mut idx = vec![0usize; lists.len()];
        loop {
            let gens: Vec<Af> = idx.iter().zip(&lists).map(|(&i, l)| l[i].clone()).collect();
            let distinct = {
                let mut v = gens.clone();
                v.sort();
                v.dedup();
                v.len() == gens.len()
            };
            if distinct {
                let mut all = existing.to_vec();
                all.extend(gens);
                let mut g = group(all);
                if g.order() == BigInt::from(order) && g.is_transitive(true) {
                    let ok = alt.is_none_or(|a| g.is_subgroup(&mut self.a6, true).ok() == Some(a))
                        && profile.is_none_or(|p| order_profile(&mut g) == *p)
                        && anti_profile.is_none_or(|p| order_profile(&mut g) != *p);
                    if ok {
                        return Some(g);
                    }
                }
            }
            // `itertools.product` order: the last index varies fastest.
            let mut k = lists.len();
            loop {
                if k == 0 {
                    return None;
                }
                k -= 1;
                idx[k] += 1;
                if idx[k] < lists[k].len() {
                    break;
                }
                idx[k] = 0;
            }
        }
    }

    fn match_known(&mut self, mut g: PermGroup, alt: Option<bool>) -> Option<PermGroup> {
        let needed: Vec<BigInt> = g.gens.iter().map(|x| perm::stats::order(x)).collect();
        let order = num_traits::ToPrimitive::to_u64(&g.order()).unwrap();
        let profile = order_profile(&mut g);
        self.search(&[], &needed, order, alt, Some(&profile), None)
    }
}

/// `find_transitive_subgroups_of_S6(*targets)`: the groups found, in the
/// order SymPy finds them, by their names.
pub fn find_transitive_subgroups_of_s6(targets: &[String]) -> Vec<(String, PermGroup)> {
    let has = |n: &str| targets.iter().any(|t| t == n);
    let mut s6 = symmetric_group(6);
    let mut s = Search {
        s6_by_order: elts_by_order(&mut s6),
        a6: alternating_group(6),
    };
    let mut found: Vec<(String, PermGroup)> = Vec::new();
    let finish = |found: &mut Vec<(String, PermGroup)>, name: &str, g: Option<PermGroup>| {
        if let Some(g) = g {
            match found.iter_mut().find(|(n, _)| n == name) {
                Some(e) => e.1 = g,
                None => found.push((name.to_string(), g)),
            }
        }
    };
    let b = |n: u32| BigInt::from(n);
    let mut a4 = None;
    if has("A4") || has("A4 x C2") {
        a4 = s.match_known(alternating_group(4), None);
        finish(&mut found, "A4", a4.clone());
    }
    let mut s4m = None;
    if has("S4-") || has("S4 x C2") {
        s4m = s.match_known(symmetric_group(4), Some(false));
        finish(&mut found, "S4-", s4m.clone());
    }
    if has("S4+") {
        let g = s.match_known(symmetric_group(4), Some(true));
        finish(&mut found, "S4+", g);
    }
    if has("A4 x C2")
        && let Some(a4) = &a4
    {
        let anti = order_profile(&mut symmetric_group(4));
        let g = s.search(&a4.gens, &[b(2)], 24, None, None, Some(&anti));
        finish(&mut found, "A4 x C2", g);
    }
    if has("S4 x C2")
        && let Some(s4m) = &s4m
    {
        let g = s.search(&s4m.gens, &[b(2)], 48, None, None, None);
        finish(&mut found, "S4 x C2", g);
    }
    let n_gens = vec![p(&[&[0, 1, 2]]), p(&[&[3, 4, 5]])];
    if has("G18") {
        let g = s.search(&n_gens, &[b(2)], 18, None, None, None);
        finish(&mut found, "G18", g);
    }
    if has("G36-") {
        let g = s.search(&n_gens, &[b(2), b(2)], 36, Some(false), None, None);
        finish(&mut found, "G36-", g);
    }
    if has("G36+") {
        let g = s.search(&n_gens, &[b(4)], 36, Some(true), None, None);
        finish(&mut found, "G36+", g);
    }
    if has("G72") {
        let g = s.search(&n_gens, &[b(4), b(2)], 72, None, None, None);
        finish(&mut found, "G72", g);
    }
    for (name, known) in [
        ("PSL2(F5)", alternating_group(5)),
        ("PGL2(F5)", symmetric_group(5)),
        ("C6", cyclic_group(6)),
        ("S3", symmetric_group(3)),
        ("D6", dihedral_group(6)),
        ("A6", alternating_group(6)),
        ("S6", symmetric_group(6)),
    ] {
        if has(name) {
            let g = s.match_known(known, None);
            finish(&mut found, name, g);
        }
    }
    found
}
