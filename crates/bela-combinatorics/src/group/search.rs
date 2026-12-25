//! Backtrack search for the subgroup of elements with a property
//! (`subgroup_search`, [1] Holt, Section 4.6.2) and the centralizer and
//! center built on it.

use super::series::group;
use super::{PermGroup, bsgs, orbits};
use crate::perm::{self, Af};
use crate::pyset::IntSet;
use crate::{Error, ErrorKind, Result};

/// A property of group elements.
pub type Prop<'a> = dyn FnMut(&[usize]) -> Result<bool> + 'a;
/// A pruning test at one level, given the computed words so far.
pub type Test<'a> = Box<dyn FnMut(&[Af]) -> Result<bool> + 'a>;

impl PermGroup {
    /// `subgroup_search(prop, base, strong_gens, tests, init_subgroup)`.
    pub fn subgroup_search(
        &mut self,
        prop: &mut Prop<'_>,
        bsgs_in: Option<(Vec<usize>, Vec<Af>)>,
        tests: Option<Vec<Test<'_>>>,
        init_subgroup: Option<PermGroup>,
    ) -> Result<PermGroup> {
        let (base, strong_gens) = match bsgs_in {
            Some(b) => b,
            None => {
                let r = self.schreier_sims_incremental(&[], None);
                (r.base, r.strong_gens)
            }
        };
        let base_len = base.len();
        if base_len == 0 {
            return Err(Error {
                kind: ErrorKind::Index,
                message: "list index out of range".into(),
            });
        }
        let degree = self.degree;
        let identity = perm::identity(degree);
        let mut ordering: Vec<i64> = bsgs::base_ordering(&base, degree)
            .into_iter()
            .map(|x| x as i64)
            .collect();
        ordering.push(degree as i64);
        ordering.push(-1);
        let bo = |p: usize| ordering[p];
        let distr = bsgs::distribute_gens_by_base(&base, &strong_gens, degree);
        let (basic_orbits, transversals, _) = bsgs::orbits_transversals_from_bsgs(&base, &distr);
        let init = init_subgroup.unwrap_or_else(|| PermGroup::from_gens(vec![identity.clone()]));
        let mut tests: Vec<Test<'_>> = match tests {
            Some(t) => t,
            None => (0..base_len)
                .map(|_| Box::new(|_: &[Af]| Ok(true)) as Test<'_>)
                .collect(),
        };
        let get_reps = |orbits: &[Vec<usize>]| -> Vec<usize> {
            orbits
                .iter()
                .map(|o| *o.iter().min_by_key(|&&x| ordering[x]).unwrap())
                .collect()
        };
        let mut f = base_len - 1;
        let mut l: isize = base_len as isize - 1;
        let r = init.schreier_sims_incremental(&base, None);
        let mut res_base = r.base;
        let mut res_strong_gens = r.strong_gens;
        let mut res_distr = bsgs::distribute_gens_by_base(&res_base, &res_strong_gens, init.degree);
        let mut res_generators = init.gens.clone();
        let mut res_init_orbits: Vec<Vec<usize>> = (0..base_len)
            .map(|i| orbits::orbit(degree, &res_distr[i], res_base[i]))
            .collect();
        let mut orbit_reps: Vec<Vec<usize>> = vec![Vec::new(); base_len];
        let mut cur_orbits = orbits::orbits(degree, &res_distr[f]);
        orbit_reps[f] = get_reps(&cur_orbits);
        let pos = orbit_reps[f]
            .iter()
            .position(|&x| x == base[f])
            .ok_or_else(|| Error::value("list.remove(x): x not in list"))?;
        orbit_reps[f].remove(pos);
        let mut c = vec![0usize; base_len];
        let mut u: Vec<Af> = vec![identity.clone(); base_len];
        let mut sorted_orbits: Vec<Vec<usize>> = basic_orbits
            .iter()
            .map(|o| {
                let mut s = o.clone();
                s.sort_by_key(|&p| ordering[p]);
                s
            })
            .collect();
        let mut mu: Vec<usize> = vec![0; base_len];
        let mut nu: Vec<usize> = vec![0; base_len];
        let update_nu = |l: usize,
                         nu: &mut Vec<usize>,
                         sorted_orbits: &[Vec<usize>],
                         res_init_orbits: &[Vec<usize>]| {
            let ti = basic_orbits[l].len() + 1 - res_init_orbits[l].len();
            nu[l] = if ti >= sorted_orbits[l].len() {
                degree
            } else {
                sorted_orbits[l][ti]
            };
        };
        let lu = l as usize;
        mu[lu] = degree + 1;
        update_nu(lu, &mut nu, &sorted_orbits, &res_init_orbits);
        let mut cw: Vec<Af> = vec![identity.clone(); base_len];
        loop {
            // apply all the tests
            loop {
                let lu = l as usize;
                if lu + 1 >= base_len {
                    break;
                }
                let p = cw[lu][base[lu]];
                if !(orbit_reps[lu].contains(&p) && bo(mu[lu]) < bo(p) && bo(p) < bo(nu[lu])) {
                    break;
                }
                if !(tests[lu])(&cw)? {
                    break;
                }
                let new_point = p;
                res_base[lu] = new_point;
                let new_stab = orbits::stabilizer(degree, &res_distr[lu], new_point);
                res_distr[lu + 1] = new_stab.clone();
                cur_orbits = orbits::orbits(degree, &new_stab);
                orbit_reps[lu + 1] = get_reps(&cur_orbits);
                l += 1;
                let lu = l as usize;
                let mut temp: Vec<usize> =
                    basic_orbits[lu].iter().map(|&pt| cw[lu - 1][pt]).collect();
                temp.sort_by_key(|&pt| ordering[pt]);
                sorted_orbits[lu] = temp;
                let mut new_mu = degree + 1;
                for i in 0..lu {
                    if res_init_orbits[i].contains(&base[lu]) {
                        let cand = cw[i][base[i]];
                        if bo(cand) > bo(new_mu) {
                            new_mu = cand;
                        }
                    }
                }
                mu[lu] = new_mu;
                update_nu(lu, &mut nu, &sorted_orbits, &res_init_orbits);
                c[lu] = 0;
                let tp = sorted_orbits[lu][c[lu]];
                let gamma = cw[lu - 1].iter().position(|&x| x == tp).unwrap();
                u[lu] = transversals[lu].get(&gamma).unwrap().clone();
                cw[lu] = perm::rmul(&cw[lu - 1], &u[lu]);
            }
            // lines 17 & 18: apply the tests to the group element found
            let lu = l as usize;
            let g = cw[lu].clone();
            let tp = g[base[lu]];
            if lu == base_len - 1
                && bo(mu[lu]) < bo(tp)
                && bo(tp) < bo(nu[lu])
                && orbit_reps[lu].contains(&tp)
                && (tests[lu])(&cw)?
                && prop(&g)?
            {
                res_generators.push(g.clone());
                res_base = base.clone();
                res_strong_gens.push(g);
                res_distr = bsgs::distribute_gens_by_base(&res_base, &res_strong_gens, init.degree);
                res_init_orbits = (0..base_len)
                    .map(|i| orbits::orbit(degree, &res_distr[i], res_base[i]))
                    .collect();
                orbit_reps[f] = get_reps(&cur_orbits);
                l = f as isize;
            }
            // line 23: go up the tree until in the first branch not fully
            // searched
            while l >= 0 && c[l as usize] + 1 == basic_orbits[l as usize].len() {
                l -= 1;
            }
            if l == -1 {
                return Ok(group(res_generators));
            }
            let lu = l as usize;
            if lu < f {
                f = lu;
                c[lu] = 0;
                let temp_orbits = orbits::orbits(degree, &res_distr[f]);
                orbit_reps[f] = get_reps(&temp_orbits);
                mu[lu] = degree + 1;
                update_nu(lu, &mut nu, &sorted_orbits, &res_init_orbits);
            }
            c[lu] += 1;
            let gamma = if lu == 0 {
                sorted_orbits[lu][c[lu]]
            } else {
                let target = sorted_orbits[lu][c[lu]];
                cw[lu - 1].iter().position(|&x| x == target).unwrap()
            };
            u[lu] = transversals[lu].get(&gamma).unwrap().clone();
            cw[lu] = if lu == 0 {
                u[lu].clone()
            } else {
                perm::rmul(&cw[lu - 1], &u[lu])
            };
        }
    }

    /// `centralizer(other)` for the group generated by `other_gens`
    /// (`None`: the group itself).
    #[allow(clippy::needless_range_loop)]
    pub fn centralizer(&mut self, other: &mut PermGroup) -> Result<Option<PermGroup>> {
        if other.is_trivial() || self.is_trivial() {
            return Ok(None);
        }
        if self.degree != other.degree {
            // Both on all the points: those a group doesn't have are fixed.
            let degree = self.degree.max(other.degree);
            let extended = |g: &PermGroup| {
                let extend = |p: &Af| p.iter().copied().chain(p.len()..degree).collect();
                PermGroup::from_gens(g.gens.iter().map(extend).collect())
            };
            return extended(self).centralizer(&mut extended(other));
        }
        let degree = self.degree;
        let identity = perm::identity(degree);
        let mut orbs: Vec<Vec<usize>> = orbits::orbits(other.degree, &other.gens)
            .into_iter()
            .map(|o| IntSet::from_ints(o).to_vec())
            .collect();
        orbs.sort_by_key(|o| std::cmp::Reverse(o.len()));
        let num_orbits = orbs.len();
        let mut long_base = Vec::new();
        let mut orbit_reps = vec![0usize; num_orbits];
        let mut orbit_descr = vec![0usize; degree];
        for (i, orbit) in orbs.iter().enumerate() {
            orbit_reps[i] = orbit[0];
            for &p in orbit {
                orbit_descr[p] = i;
            }
            long_base.extend_from_slice(orbit);
        }
        let r = self.schreier_sims_incremental(&long_base, None);
        let (mut base, strong_gens) = (r.base, r.strong_gens);
        let distr = bsgs::distribute_gens_by_base(&base, &strong_gens, degree);
        let mut i = 0;
        for k in 0..base.len() {
            i = k;
            if distr[k] == [identity.clone()] {
                break;
            }
        }
        base.truncate(i);
        let base_len = i;
        if base_len == 0 {
            return Err(Error {
                kind: ErrorKind::Index,
                message: "list index out of range".into(),
            });
        }
        let mut j = 0;
        for k in 0..num_orbits {
            j = k;
            if orbs[k].contains(&base[base_len - 1]) {
                break;
            }
        }
        let rel = j + 1;
        let trs: Vec<super::dict::Transversal> = (0..rel)
            .map(|k| {
                orbits::orbit_transversal(other.degree, &other.gens, orbit_reps[k])
                    .into_iter()
                    .map(|(p, a, _)| (p, a))
                    .collect()
            })
            .collect();
        let mut tests: Vec<Test<'_>> = Vec::new();
        for l in 0..base_len {
            if orbit_reps.contains(&base[l]) {
                tests.push(Box::new(|_: &[Af]| Ok(true)));
            } else {
                let (bl, descr, reps, trs) = (base[l], &orbit_descr, &orbit_reps, &trs);
                tests.push(Box::new(move |cw: &[Af]| {
                    let g = &cw[l];
                    let ri = descr[bl];
                    let rep = reps[ri];
                    let tr = trs
                        .get(ri)
                        .and_then(|t| t.get(&bl))
                        .ok_or_else(|| Error::type_("'NoneType' object is not subscriptable"))?;
                    Ok(g[bl] == tr[g[rep]])
                }));
            }
        }
        let ogens = other.gens.clone();
        let mut prop = |g: &[usize]| -> Result<bool> {
            Ok(ogens.iter().all(|h| perm::rmul(g, h) == perm::rmul(h, g)))
        };
        self.subgroup_search(&mut prop, Some((base, strong_gens)), Some(tests), None)
            .map(Some)
    }

    /// `center()`.
    pub fn center(&mut self) -> Result<Vec<Af>> {
        if let Some(c) = &self.center {
            return Ok(c.clone());
        }
        let mut other = self.clone();
        let c = match self.centralizer(&mut other)? {
            Some(g) => g.gens,
            None => self.gens.clone(),
        };
        self.center = Some(c.clone());
        Ok(c)
    }
}
