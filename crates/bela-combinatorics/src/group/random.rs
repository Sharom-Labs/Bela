//! The randomized methods: the product replacement algorithm
//! (`random_pr`), random stabilizer elements, the random Schreier-Sims
//! algorithm, `make_perm` and uniformly random elements.

use num_bigint::BigInt;

use super::dict::Transversal;
use super::{PermGroup, bsgs, orbits};
use crate::perm::{self, Af};
use crate::{Error, ErrorKind, Rand, Result};

/// The draws of one `random_pr` step: `(s, t, x, e)`.
pub type PrStep = (usize, usize, i64, i64);

impl PermGroup {
    /// `_random_pr_init(r, n, _random_prec_n)`.
    pub fn random_pr_init(
        &mut self,
        r: usize,
        n: usize,
        prec: Option<&[PrStep]>,
        rng: &mut dyn Rand,
    ) -> Result<()> {
        let mut rg: Vec<Af> = self.gens.clone();
        let k = rg.len();
        for i in k..r {
            rg.push(rg[i - k].clone());
        }
        rg.push(perm::identity(self.degree));
        self.random_gens = rg;
        for i in 0..n {
            let step = prec.map(|p| p[i]);
            self.random_pr(11, 50, step, rng)?;
        }
        Ok(())
    }

    /// `random_pr(gen_count, iterations, _random_prec)`.
    pub fn random_pr(
        &mut self,
        gen_count: usize,
        iterations: usize,
        prec: Option<PrStep>,
        rng: &mut dyn Rand,
    ) -> Result<Af> {
        if self.random_gens.is_empty() {
            self.random_pr_init(gen_count, iterations, None, rng)?;
        }
        let r = self.random_gens.len() - 1;
        let (s, mut t, x, e) = match prec {
            Some(p) => p,
            None => {
                let s = rng.below(r)?;
                let t = rng.below(r - 1)?;
                let x = [1, 2][rng.below(2)?];
                let e = [-1, 1][rng.below(2)?];
                (s, t, x, e)
            }
        };
        if t == s {
            t = r - 1;
        }
        let rg = &mut self.random_gens;
        let pt = perm::pow(&rg[t], e);
        if x == 1 {
            rg[s] = perm::rmul(&rg[s], &pt);
            rg[r] = perm::rmul(&rg[r], &rg[s]);
        } else {
            rg[s] = perm::rmul(&pt, &rg[s]);
            rg[r] = perm::rmul(&rg[s], &rg[r]);
        }
        Ok(rg[r].clone())
    }

    /// `random_stab(alpha, schreier_vector, _random_prec)`.
    pub fn random_stab(
        &mut self,
        alpha: usize,
        sv: Option<&[Option<i64>]>,
        prec: Option<Af>,
        rng: &mut dyn Rand,
    ) -> Result<Af> {
        let sv = match sv {
            Some(v) => v.to_vec(),
            None => orbits::schreier_vector(self.degree, &self.gens, alpha),
        };
        let rand = match prec {
            Some(p) => p,
            None => self.random_pr(11, 50, None, rng)?,
        };
        let beta = rand[alpha];
        let h = orbits::orbit_rep(self.degree, &self.gens, beta, &sv)
            .ok_or_else(|| Error::value("random element left the orbit"))?;
        Ok(perm::rmul(&perm::invert(&h), &rand))
    }

    /// `schreier_sims_random(base, gens, consec_succ, _random_prec)`; the
    /// random elements come from `prec` (popped from the end) if given.
    pub fn schreier_sims_random(
        &mut self,
        base: &[usize],
        gens: Option<&[Af]>,
        consec_succ: usize,
        mut prec: Option<Vec<Af>>,
        rng: &mut dyn Rand,
    ) -> Result<(Vec<usize>, Vec<Af>)> {
        let mut base = base.to_vec();
        let gens: Vec<Af> = gens.map_or_else(|| self.gens.clone(), |g| g.to_vec());
        let n = self.degree;
        for g in &gens {
            if base.iter().all(|&x| g[x] == x) {
                let new = (0..n).find(|&p| g[p] != p).unwrap_or(n);
                base.push(new);
            }
        }
        let mut distr = bsgs::distribute_gens_by_base(&base, &gens, n);
        let mut trs: Vec<Transversal> = (0..base.len())
            .map(|i| bsgs::transversal(n, &distr[i], base[i]).0)
            .collect();
        let mut c = 0;
        while c < consec_succ {
            let g = match prec.as_mut() {
                Some(p) => p.pop().ok_or_else(|| Error::value("pop from empty list"))?,
                None => self.random_pr(11, 50, None, rng)?,
            };
            let (h, j) = bsgs::strip(&g, &base, &trs);
            let mut sifted = true;
            if j <= base.len() {
                sifted = false;
            } else if !perm::is_identity(&h) {
                sifted = false;
                let moved = (0..n).find(|&p| h[p] != p).unwrap();
                base.push(moved);
                distr.push(Vec::new());
            }
            if sifted {
                c += 1;
            } else {
                for l in 1..j {
                    distr[l].push(h.clone());
                    let t = bsgs::transversal(n, &distr[l], base[l]).0;
                    if l < trs.len() {
                        trs[l] = t;
                    } else {
                        trs.push(t);
                    }
                }
                c = 0;
            }
        }
        let mut sg = distr[0].clone();
        let Some(level1) = distr.get(1) else {
            return Err(Error {
                kind: ErrorKind::Index,
                message: "list index out of range".into(),
            });
        };
        for g in level1 {
            if !sg.contains(g) {
                sg.push(g.clone());
            }
        }
        Ok((base, sg))
    }

    /// `make_perm(n, seed)`: the product of `n` generators picked by
    /// `rng` (SymPy's `_randrange(seed)`).
    pub fn make_perm(&self, n: usize, rng: &mut dyn Rand) -> Result<Af> {
        let mut result = perm::identity(self.degree);
        let m = self.gens.len();
        for _ in 0..n {
            let p = &self.gens[rng.below(m)?];
            result = perm::rmul(&result, p);
        }
        Ok(result)
    }

    /// `random()`: a uniformly random element.
    pub fn random(&mut self, rng: &mut dyn Rand) -> Result<Af> {
        let order = self.order();
        let rank = rng.randrange(&order)?;
        self.coset_unrank(&rank)?
            .ok_or_else(|| Error::value("rank out of range"))
    }

    /// The element of rank `rank` (`coset_unrank(rank, af=True)`).
    pub fn coset_unrank(&mut self, rank: &BigInt) -> Result<Option<Af>> {
        use num_integer::Integer as _;
        use num_traits::{Signed as _, ToPrimitive as _};
        if rank.is_negative() || *rank >= self.order() {
            return Ok(None);
        }
        let base = self.base();
        if base.is_empty() {
            return Ok(Some(perm::identity(self.degree)));
        }
        let trs = self.basic_transversals();
        let orbs = self.basic_orbits();
        let mut rank = rank.clone();
        let mut factors: Vec<Af> = Vec::new();
        for i in 0..base.len() {
            let (q, c) = rank.div_mod_floor(&BigInt::from(trs[i].len()));
            rank = q;
            let v = orbs[i][c.to_usize().unwrap()];
            factors.push(trs[i].get(&v).unwrap().clone());
        }
        let refs: Vec<&[usize]> = factors.iter().map(|f| f.as_slice()).collect();
        Ok(Some(perm::rmuln(&refs)))
    }
}
