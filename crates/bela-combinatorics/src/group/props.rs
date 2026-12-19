//! The property queries of a group (`is_abelian`, `is_subgroup`,
//! `is_normal`, `is_transitive`, the symmetric/alternating tests, ...),
//! cached on the group where SymPy caches them.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::{PermGroup, bsgs, orbits};
use crate::perm::{self, Af};
use crate::{Error, Rand, Result};

/// `_distinct_primes_lemma(primes)`: `true` when no `p_j = 1 mod p_i`.
pub fn distinct_primes_lemma(primes: &[BigInt]) -> bool {
    let mut p = primes.to_vec();
    p.sort();
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            if p[j].mod_floor(&p[i]).is_one() {
                return false;
            }
        }
    }
    true
}

impl PermGroup {
    /// `is_abelian`.
    pub fn is_abelian(&mut self) -> bool {
        if let Some(a) = self.is_abelian {
            return a;
        }
        self.is_abelian = Some(true);
        for x in &self.gens {
            for y in &self.gens {
                if y <= x {
                    continue;
                }
                if !perm::commutes_with(x, y) {
                    self.is_abelian = Some(false);
                    return false;
                }
            }
        }
        true
    }

    /// `self == other` for groups: the same generators.
    pub fn same_node(&self, other: &PermGroup) -> bool {
        self.gens == other.gens
    }

    /// `is_subgroup(G, strict)` for a permutation group `G`.
    pub fn is_subgroup(&mut self, g: &mut PermGroup, strict: bool) -> Result<bool> {
        if self.same_node(g) || self.gens[0].is_empty() {
            return Ok(true);
        }
        if !g.order().mod_floor(&self.order()).is_zero() {
            return Ok(false);
        }
        if !(self.degree == g.degree || (self.degree < g.degree && !strict)) {
            return Ok(false);
        }
        for x in self.gens.clone() {
            if !g.contains(&x, strict)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `equals(other)`.
    pub fn equals(&mut self, other: &mut PermGroup) -> Result<bool> {
        let mut a = self.gens.clone();
        let mut b = other.gens.clone();
        a.sort();
        a.dedup();
        b.sort();
        b.dedup();
        if a == b {
            return Ok(true);
        }
        for g in &a {
            if !other.contains(g, true)? {
                return Ok(false);
            }
        }
        for g in &b {
            if !self.contains(g, true)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `is_normal(gr, strict)`.
    pub fn is_normal(&mut self, gr: &mut PermGroup, strict: bool) -> Result<bool> {
        if !self.is_subgroup(gr, strict)? {
            return Ok(false);
        }
        let (ds, dg) = (self.degree, gr.degree);
        if self.is_trivial() && (ds == dg || !strict) {
            return Ok(true);
        }
        if gr.is_abelian == Some(true) {
            return Ok(true);
        }
        let mut new_self = PermGroup::from_gens(self.gens.clone());
        let mut other_gens = gr.gens.clone();
        if !strict && ds != dg {
            if ds < dg {
                let mut g = new_self.gens.clone();
                g.push(perm::identity(dg));
                new_self = PermGroup::from_gens(PermGroup::normalize_gens(g, true, None));
            } else {
                let mut g = gr.gens.clone();
                g.push(perm::identity(ds));
                other_gens = PermGroup::normalize_gens(g, true, None);
            }
        }
        let gens2 = new_self.gens.clone();
        for g1 in &other_gens {
            for g2 in &gens2 {
                let p = perm::rmuln(&[g1, g2, &perm::invert(g1)]);
                if new_self.coset_factor_index(&p)?.is_empty() {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// `is_transitive(strict)`.
    pub fn is_transitive(&mut self, strict: bool) -> bool {
        if self.is_transitive == Some(true) {
            return true;
        }
        if strict {
            if let Some(t) = self.is_transitive {
                return t;
            }
            let ans = orbits::orbit(self.degree, &self.gens, 0).len() == self.degree;
            self.is_transitive = Some(ans);
            return ans;
        }
        let mut got = false;
        for o in orbits::orbits(self.degree, &self.gens) {
            if o.len() > 1 {
                if got {
                    return false;
                }
                got = true;
            }
        }
        got
    }

    /// `transitivity_degree`.
    pub fn transitivity_degree(&mut self) -> usize {
        if let Some(t) = self.transitivity_degree {
            return t;
        }
        let n = self.degree;
        let mut g = self.gens.clone();
        for i in 0..n {
            if orbits::orbit(n, &g, i).len() != n - i {
                self.transitivity_degree = Some(i);
                return i;
            }
            g = PermGroup::normalize_gens(orbits::stabilizer(n, &g, i), true, None);
        }
        self.transitivity_degree = Some(n);
        n
    }

    /// `max_div`: the largest proper divisor of the degree.
    pub fn max_div(&mut self) -> usize {
        if let Some(d) = self.max_div {
            return d;
        }
        let n = self.degree;
        if n == 1 {
            return 1;
        }
        let mut p = 2;
        while n % p != 0 {
            p += 1;
        }
        self.max_div = Some(n / p);
        n / p
    }

    /// `_eval_is_alt_sym_naive(only_sym, only_alt)`.
    pub fn is_alt_sym_naive(&mut self, only_sym: bool, only_alt: bool) -> Result<bool> {
        if only_sym && only_alt {
            return Err(Error::value("Both True and True cannot be set to True"));
        }
        let sym_order = perm::rank::factorial(self.degree);
        let order = self.order();
        if order == sym_order {
            self.is_sym = Some(true);
            self.is_alt = Some(false);
            return Ok(!only_alt);
        }
        if order * 2 == sym_order {
            self.is_sym = Some(false);
            self.is_alt = Some(true);
            return Ok(!only_sym);
        }
        Ok(false)
    }

    /// `_eval_is_alt_sym_monte_carlo(eps, perms)`: the random elements
    /// come from `perms` if given, else from `random_pr`.
    pub fn is_alt_sym_monte_carlo(
        &mut self,
        eps: f64,
        perms: Option<&[Af]>,
        rng: &mut dyn Rand,
    ) -> Result<bool> {
        if let Some(ps) = perms {
            return Ok(ps.iter().any(|p| bsgs::check_cycles_alt_sym(p)));
        }
        let n = self.degree as f64;
        let c_n = if self.degree < 17 { 0.34 } else { 0.57 };
        let d_n = (c_n * 2f64.ln()) / n.ln();
        let n_eps = (-eps.ln() / d_n) as i64;
        for _ in 0..n_eps.max(0) {
            let p = self.random_pr(11, 50, None, rng)?;
            if bsgs::check_cycles_alt_sym(&p) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `is_alt_sym(eps)`.
    pub fn is_alt_sym(&mut self, eps: f64, rng: &mut dyn Rand) -> Result<bool> {
        if self.is_sym == Some(true) || self.is_alt == Some(true) {
            return Ok(true);
        }
        if self.is_sym == Some(false) && self.is_alt == Some(false) {
            return Ok(false);
        }
        if self.degree < 8 {
            return self.is_alt_sym_naive(false, false);
        }
        if self.is_transitive(true) {
            return self.is_alt_sym_monte_carlo(eps, None, rng);
        }
        self.is_sym = Some(false);
        self.is_alt = Some(false);
        Ok(false)
    }

    /// `is_symmetric` (`sym`) or `is_alternating` (`!sym`).
    pub fn is_sym_or_alt(&mut self, sym: bool, rng: &mut dyn Rand) -> Result<bool> {
        let cached = if sym { self.is_sym } else { self.is_alt };
        if let Some(c) = cached {
            return Ok(c);
        }
        if self.degree >= 8 {
            if self.is_transitive(true) {
                if self.is_alt_sym_monte_carlo(0.05, None, rng)? {
                    let odd = self.gens.iter().any(|g| perm::parity(g) == 1);
                    self.is_sym = Some(odd);
                    self.is_alt = Some(!odd);
                    return Ok(if sym { odd } else { !odd });
                }
                return self.is_alt_sym_naive(sym, !sym);
            }
            self.is_sym = Some(false);
            self.is_alt = Some(false);
            return Ok(false);
        }
        self.is_alt_sym_naive(sym, !sym)
    }

    /// `is_cyclic`.
    pub fn is_cyclic(&mut self) -> bool {
        if let Some(c) = self.is_cyclic {
            return c;
        }
        if self.gens.len() == 1 {
            self.is_cyclic = Some(true);
            self.is_abelian = Some(true);
            return true;
        }
        if self.is_abelian == Some(false) {
            self.is_cyclic = Some(false);
            return false;
        }
        let order = self.order();
        if order < BigInt::from(6) {
            self.is_abelian = Some(true);
            if order != BigInt::from(4) {
                self.is_cyclic = Some(true);
                return true;
            }
        }
        let factors = bela_ntheory::factorint(&order);
        if factors.iter().all(|f| f.1 == 1) {
            if self.is_abelian == Some(true) {
                self.is_cyclic = Some(true);
                return true;
            }
            let primes: Vec<BigInt> = factors.iter().map(|f| f.0.clone()).collect();
            if distinct_primes_lemma(&primes) {
                self.is_cyclic = Some(true);
                self.is_abelian = Some(true);
                return true;
            }
        }
        if !self.is_abelian() {
            self.is_cyclic = Some(false);
            return false;
        }
        let identity = self.identity();
        let c = factors.iter().filter(|f| f.1 > 1).all(|(p, _)| {
            let e = (&order / p).to_i64().unwrap_or(i64::MAX);
            self.gens.iter().any(|g| perm::pow(g, e) != identity)
        });
        self.is_cyclic = Some(c);
        c
    }

    /// `is_dihedral`.
    pub fn is_dihedral(&mut self) -> bool {
        if let Some(d) = self.is_dihedral {
            return d;
        }
        let order = self.order();
        let set = |s: &mut Self, v: bool| {
            s.is_dihedral = Some(v);
            v
        };
        if order.is_odd() {
            return set(self, false);
        }
        if order == BigInt::from(2) {
            return set(self, true);
        }
        if order == BigInt::from(4) {
            let c = !self.is_cyclic();
            return set(self, c);
        }
        if self.is_abelian() {
            return set(self, false);
        }
        let n = (&order / 2u32).to_usize().unwrap_or(usize::MAX);
        let order_of = |g: &[usize]| perm::stats::order(g).to_usize().unwrap_or(0);
        if self.gens.len() == 2 {
            let (mut x, mut y) = (self.gens[0].clone(), self.gens[1].clone());
            let (mut a, mut b) = (order_of(&x), order_of(&y));
            if a < b {
                std::mem::swap(&mut x, &mut y);
                std::mem::swap(&mut a, &mut b);
            }
            if a == 2 && b == 2 {
                return set(self, true);
            }
            if a == n && b == 2 && perm::mul(&perm::mul(&y, &x), &y) == perm::invert(&x) {
                return set(self, true);
            }
        }
        let mut order_2 = Vec::new();
        let mut order_n = Vec::new();
        for p in self.elements() {
            let k = order_of(&p);
            if k == 2 {
                order_2.push(p);
            } else if k == n {
                order_n.push(p);
            }
        }
        if order_2.len() != n + 1 - (n % 2) {
            return set(self, false);
        }
        if order_n.is_empty() {
            return set(self, false);
        }
        let x = order_n[0].clone();
        let mut y = order_2[0].clone();
        if n % 2 == 0 && y == perm::pow(&x, (n / 2) as i64) {
            y = order_2[1].clone();
        }
        let d = perm::mul(&perm::mul(&y, &x), &y) == perm::invert(&x);
        set(self, d)
    }

    /// `is_elementary(p)`.
    pub fn is_elementary(&mut self, p: &BigInt) -> bool {
        self.is_abelian() && self.gens.iter().all(|g| perm::stats::order(g) == *p)
    }
}
