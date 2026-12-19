//! Membership and cosets: `coset_factor`, `coset_rank`, `contains`,
//! `order`, `generator_product`, `coset_transversal`, the coset
//! representatives and the coset table of a subgroup.

use num_bigint::BigInt;
use num_traits::One as _;

use super::PermGroup;
use super::bsgs::base_ordering;
use crate::perm::{self, Af};
use crate::{Error, Result};

impl PermGroup {
    /// `order()`.
    pub fn order(&mut self) -> BigInt {
        if let Some(o) = &self.order {
            return o.clone();
        }
        if self.is_sym == Some(true) {
            let o = crate::perm::rank::factorial(self.degree);
            self.order = Some(o.clone());
            self.order_is_integer = true;
            return o;
        }
        if self.is_alt == Some(true) {
            let o: BigInt = crate::perm::rank::factorial(self.degree) / 2u32;
            self.order = Some(o.clone());
            self.order_is_integer = true;
            return o;
        }
        let m = self
            .basic_transversals()
            .iter()
            .fold(BigInt::one(), |acc, t| acc * t.len());
        self.order = Some(m.clone());
        m
    }

    /// `coset_factor(g, factor_index=True)`: the points `beta_i` with
    /// `g = u_0(beta_0) * ...` (empty when `g` is not in the group).
    pub fn coset_factor_index(&mut self, g: &[usize]) -> Result<Vec<usize>> {
        if g.len() != self.degree {
            return Err(Error::value(
                "g should be the same size as permutations of G",
            ));
        }
        let orbs = self.basic_orbits();
        let base = self.base();
        let mut h = g.to_vec();
        let mut factors = Vec::with_capacity(base.len());
        for (i, &b) in base.iter().enumerate() {
            let beta = h[b];
            if beta == b {
                factors.push(beta);
                continue;
            }
            if orbs[i].binary_search(&beta).is_err() {
                return Ok(Vec::new());
            }
            let u = self.transversals[i].get(&beta).unwrap();
            // `_af_rmul(_af_invert(u), h)` indexes the inverse with `h`'s
            // values: a point past the degree is Python's `IndexError`.
            if h.iter().any(|&v| v >= u.len()) {
                return Err(Error {
                    kind: crate::ErrorKind::Index,
                    message: "list index out of range".into(),
                });
            }
            h = perm::rmul(&perm::invert(u), &h);
            factors.push(beta);
        }
        if !perm::is_identity(&h) {
            return Ok(Vec::new());
        }
        Ok(factors)
    }

    /// `coset_factor(g)`: the transversal elements.
    pub fn coset_factor(&mut self, g: &[usize]) -> Result<Vec<Af>> {
        let f = self.coset_factor_index(g)?;
        let trs = self.basic_transversals();
        Ok(f.iter()
            .enumerate()
            .map(|(i, b)| trs[i].get(b).unwrap().clone())
            .collect())
    }

    /// `coset_rank(g)`.
    pub fn coset_rank(&mut self, g: &[usize]) -> Result<Option<BigInt>> {
        let f = self.coset_factor_index(g)?;
        if f.is_empty() {
            return Ok(None);
        }
        let mut rank = BigInt::from(0);
        let mut b = BigInt::one();
        for (i, k) in f.iter().enumerate() {
            let j = self.basic_orbits[i].iter().position(|x| x == k).unwrap();
            rank += &b * j;
            b *= self.transversals[i].len();
        }
        Ok(Some(rank))
    }

    /// `contains(g, strict)`.
    pub fn contains(&mut self, g: &[usize], strict: bool) -> Result<bool> {
        let mut g = g.to_vec();
        if g.len() != self.degree {
            if strict {
                return Ok(false);
            }
            if g.len() > self.degree {
                return Err(Error::value(format!(
                    "max element should not exceed {}",
                    self.degree as i64 - 1
                )));
            }
            let l = g.len();
            g.extend(l..self.degree);
        }
        if self.gens.contains(&g) {
            return Ok(true);
        }
        Ok(!self.coset_factor_index(&g)?.is_empty())
    }

    /// `generator_product(g, original)`: strong generators (or, with
    /// `original`, generators) whose product, last first, is `g`.
    pub fn generator_product(&mut self, g: &[usize], original: bool) -> Result<Vec<Af>> {
        if perm::is_identity(g) {
            return Ok(Vec::new());
        }
        let sg = self.strong_gens();
        if sg.iter().any(|s| s == g) {
            if !original || self.gens.iter().any(|s| s == g) {
                return Ok(vec![g.to_vec()]);
            }
            let slp = self.slp_of(g)?;
            let mut product = Vec::new();
            for s in slp {
                product.extend(self.generator_product(&s, true)?);
            }
            return Ok(product);
        }
        let ginv = perm::invert(g);
        if sg.contains(&ginv) {
            if !original || self.gens.contains(&ginv) {
                return Ok(vec![g.to_vec()]);
            }
            let slp = self.slp_of(&ginv)?;
            let mut product = Vec::new();
            for s in slp {
                product.extend(self.generator_product(&s, true)?);
            }
            product.reverse();
            return Ok(product.iter().map(|p| perm::invert(p)).collect());
        }
        let f = self.coset_factor_index(g)?;
        let mut product = Vec::new();
        for (i, j) in f.iter().enumerate() {
            let slp = self.transversal_slp[i].get(j).unwrap().clone();
            for s in slp {
                let s = self.strong_gens[s].clone();
                if !original {
                    product.push(s);
                } else {
                    product.extend(self.generator_product(&s, true)?);
                }
            }
        }
        Ok(product)
    }

    fn slp_of(&self, g: &[usize]) -> Result<Vec<Af>> {
        self.strong_gens_slp
            .get(&g.to_vec())
            .cloned()
            .ok_or_else(|| Error::value("strong generator without a word"))
    }

    /// `coset_transversal(H)`: a right transversal of `H`, the identity
    /// first.
    pub fn coset_transversal(&mut self, h: &mut PermGroup) -> Result<Vec<Af>> {
        if !h.is_subgroup(self, true)? {
            return Err(Error::value("The argument must be a subgroup"));
        }
        if h.order() == BigInt::one() {
            return Ok(self.elements());
        }
        let hbase = h.base();
        self.schreier_sims_with_base(Some(&hbase));
        let base = self.base();
        let degree = self.degree;
        let ordering = base_ordering(&base, degree);
        let identity = perm::identity(degree);
        let transversals: Vec<Vec<Af>> = self
            .basic_transversals()
            .iter()
            .enumerate()
            .map(|(l, t)| {
                let mut v: Vec<Af> = t.values().cloned().collect();
                v.sort_by_key(|x| ordering[x[base[l]]]);
                v
            })
            .collect();
        let orbits = h.basic_orbits();
        let h_stabs = h.basic_stabilizers();
        let g_stabs = self.basic_stabilizers();
        let indices: Vec<BigInt> = g_stabs
            .iter()
            .zip(&h_stabs)
            .map(|(x, y)| {
                PermGroup::from_gens(PermGroup::normalize_gens(x.clone(), true, None)).order()
                    / PermGroup::from_gens(PermGroup::normalize_gens(y.clone(), true, None)).order()
            })
            .collect();
        let mut t: Vec<Af> = if g_stabs.len() > h_stabs.len() {
            PermGroup::from_gens(PermGroup::normalize_gens(
                g_stabs[h_stabs.len()].clone(),
                true,
                None,
            ))
            .elements()
        } else {
            vec![identity.clone()]
        };
        let mut t_len = t.len();
        for l in (0..h_stabs.len()).rev() {
            let mut t_next: Vec<Af> = Vec::new();
            let target = &indices[l];
            'outer: for u in &transversals[l] {
                if *u == identity {
                    continue;
                }
                let b = ordering[u[base[l]]];
                for x in &t {
                    let p = perm::mul(x, u);
                    if orbits[l].iter().all(|&o| ordering[p[o]] >= b) {
                        t_next.push(p);
                    }
                    if BigInt::from(t_len + t_next.len()) == *target {
                        break 'outer;
                    }
                }
            }
            t_len += t_next.len();
            t.extend(t_next);
        }
        let pos = t
            .iter()
            .position(|x| *x == identity)
            .ok_or_else(|| Error::value("list.remove(x): x not in list"))?;
        t.remove(pos);
        t.insert(0, identity);
        Ok(t)
    }

    /// `_coset_representative(g, H)`.
    pub fn coset_representative(&mut self, g: &[usize], h: &mut PermGroup) -> Result<Af> {
        if h.order() == BigInt::one() {
            return Ok(g.to_vec());
        }
        let hbase = h.base();
        let base = self.base();
        if base.len() < hbase.len() || base[..hbase.len()] != hbase[..] {
            self.schreier_sims_with_base(Some(&hbase));
        }
        let orbits = h.basic_orbits();
        let h_trs: Vec<Vec<Af>> = h
            .basic_transversals()
            .iter()
            .map(|t| t.values().cloned().collect())
            .collect();
        let trs: Vec<Vec<Af>> = self
            .basic_transversals()
            .iter()
            .map(|t| t.values().cloned().collect())
            .collect();
        let base = self.base();
        let ordering = base_ordering(&base, self.degree);
        fn step(
            l: usize,
            x: Af,
            orbits: &[Vec<usize>],
            h_trs: &[Vec<Af>],
            trs: &[Vec<Af>],
            base: &[usize],
            ordering: &[usize],
        ) -> Result<Af> {
            let gamma = *orbits[l].iter().min_by_key(|&&y| ordering[x[y]]).unwrap();
            let i = h_trs[l]
                .iter()
                .position(|hh| hh[base[l]] == gamma)
                .ok_or_else(|| Error::value("x not in list"))?;
            let mut x = perm::mul(&h_trs[l][i], &x);
            if l + 1 < orbits.len() {
                let mut u = trs[l].last().unwrap();
                for cand in &trs[l] {
                    u = cand;
                    if cand[base[l]] == x[base[l]] {
                        break;
                    }
                }
                let xi = perm::mul(&x, &perm::invert(u));
                x = perm::mul(&step(l + 1, xi, orbits, h_trs, trs, base, ordering)?, u);
            }
            Ok(x)
        }
        step(0, g.to_vec(), &orbits, &h_trs, &trs, &base, &ordering)
    }

    /// `coset_table(H)`: the standardized coset table (`None` where
    /// SymPy's loop falls through without returning).
    pub fn coset_table(&mut self, h: &mut PermGroup) -> Result<Option<Vec<Vec<usize>>>> {
        if !h.is_subgroup(self, true)? {
            return Err(Error::value("The argument must be a subgroup"));
        }
        let t = self.coset_transversal(h)?;
        let n = t.len();
        let mut a: Vec<Af> = Vec::new();
        for g in &self.gens {
            a.push(g.clone());
            a.push(perm::invert(g));
        }
        let mut table: Vec<Vec<usize>> = Vec::with_capacity(n);
        for ti in &t {
            let mut row = Vec::with_capacity(a.len());
            for x in &a {
                let r = self.coset_representative(&perm::mul(ti, x), h)?;
                let idx = t
                    .iter()
                    .position(|y| *y == r)
                    .ok_or_else(|| Error::value("x not in list"))?;
                row.push(idx);
            }
            table.push(row);
        }
        let na = a.len();
        let mut gamma = 1;
        for alpha in 0..n {
            for x in 0..na {
                let beta = table[alpha][x];
                if beta >= gamma {
                    if beta > gamma {
                        for y in 0..na {
                            let z = table[gamma][y];
                            table[gamma][y] = table[beta][y];
                            table[beta][y] = z;
                            for row in table.iter_mut() {
                                if row[y] == beta {
                                    row[y] = gamma;
                                } else if row[y] == gamma {
                                    row[y] = beta;
                                }
                            }
                        }
                    }
                    gamma += 1;
                }
                if gamma + 1 >= n {
                    return Ok(Some(table));
                }
            }
        }
        Ok(None)
    }
}
