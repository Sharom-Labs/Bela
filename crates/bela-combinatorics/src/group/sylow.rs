//! Sylow subgroups ([1] Holt, Chapter 4, Section 7): `sylow_subgroup`,
//! with the direct construction for symmetric and alternating groups
//! (`_sylow_alt_sym`) and `_p_elements_group` for abelian p-groups.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::homomorphism::{PermHom, block_homomorphism, orbit_homomorphism, set_order};
use super::series::group;
use super::{PermGroup, orbits};
use crate::perm::{self, Af};
use crate::pyset::IntSet;
use crate::{Error, Rand, Result};

/// Whether the order of `g` is a power of `p`, and the exponent of `p`.
fn is_p_group(g: &mut PermGroup, p: &BigInt) -> (bool, u32) {
    let mut m = g.order();
    let mut n = 0;
    while m.mod_floor(p).is_zero() {
        m /= p;
        n += 1;
        if m.is_one() {
            return (true, n);
        }
    }
    (false, n)
}

fn order_of(g: &[usize]) -> BigInt {
    perm::stats::order(g)
}

fn pow_big(g: &[usize], e: &BigInt) -> Af {
    perm::pow(g, e.to_i64().unwrap_or(0))
}

impl PermGroup {
    /// `_p_elements_group(p)`: for an abelian p-group, the subgroup of
    /// its elements of order `p` and the identity.
    pub fn p_elements_group(&mut self, p: &BigInt) -> Result<PermGroup> {
        let mut gens = self.gens.clone();
        // `sorted(..., reverse=True)` is stable.
        gens.sort_by_key(|g| std::cmp::Reverse(order_of(g)));
        let mut gens_p: Vec<Af> = gens
            .iter()
            .map(|g| pow_big(g, &(order_of(g) / p)))
            .collect();
        let mut gens_r: Vec<Af> = Vec::new();
        for i in 0..gens.len() {
            let mut x = gens[i].clone();
            let mut x_order = order_of(&x);
            let x_p = pow_big(&x, &(&x_order / p));
            let mut pg = if i > 0 {
                group(gens_p[..i].to_vec())
            } else {
                group(vec![self.identity()])
            };
            if !pg.contains(&x_p, true)? {
                gens_r.push(x_p);
            } else {
                for s in pg.generator_product(&x_p, true)? {
                    x = perm::mul(&x, &perm::invert(&s));
                }
                x_order /= p;
                gens.remove(i);
                gens_p.remove(i);
                let mut j = i - 1;
                while j < gens.len() && order_of(&gens[j]) >= x_order {
                    j += 1;
                }
                gens.insert(j, x.clone());
                gens_p.insert(j, x);
            }
        }
        Ok(group(gens_r))
    }

    /// `_sylow_alt_sym(p)`: generators of a p-Sylow subgroup of a
    /// symmetric or alternating group.
    pub fn sylow_alt_sym(&self, p: usize) -> Result<Vec<Af>> {
        let n = self.degree;
        let mut gens: Vec<Af> = Vec::new();
        let identity = perm::identity(n);
        let alt = p == 2 && self.gens.iter().all(|g| perm::parity(g) == 0);
        let mut coeffs = Vec::new();
        let mut m = n;
        while m > 0 {
            coeffs.push(m % p);
            m /= p;
        }
        let mut power = coeffs.len() - 1;
        let t01 = perm::forms::from_cycle_args(&[0, 1], None)?;
        let conj01 = |a: &Af| perm::mul(&perm::mul(&perm::mul(&t01, a), &t01), a);
        for i in 1..=power {
            if i == 1 && alt {
                continue;
            }
            let pi = p.pow(i as u32);
            let pi1 = p.pow(i as u32 - 1);
            let g: Af = (0..pi).map(|j| (j + pi1) % pi).collect();
            gens.push(perm::mul(&identity, &g));
            if alt {
                gens.push(conj01(&g));
            }
        }
        let mut start = 0;
        while power > 0 {
            let a = coeffs[power];
            for _ in 0..a {
                let mut shift: Af = Vec::new();
                if start > 0 {
                    for i in 0..p.pow(power as u32) {
                        // `shift(i, start + i)`: shift, then the transposition.
                        let c = crate::perm::cycle::Cycle::from_points(&[
                            i as i64,
                            (start + i) as i64,
                        ])?
                        .list(Some(shift.len() as i64))?;
                        shift = perm::mul(&shift, &c);
                    }
                    let j = if alt {
                        gens.push(conj01(&shift));
                        2 * (power - 1)
                    } else {
                        power
                    };
                    let first: Vec<Af> = gens[..j.min(gens.len())].to_vec();
                    for (i, g) in first.iter().enumerate() {
                        if alt && i % 2 == 1 {
                            continue;
                        }
                        gens.push(perm::mul(&perm::mul(&shift, g), &shift));
                    }
                }
                start += p.pow(power as u32);
            }
            power -= 1;
        }
        Ok(gens)
    }

    /// `sylow_subgroup(p)` (`None`: the group itself).
    pub fn sylow_subgroup(&mut self, p: &BigInt, rng: &mut dyn Rand) -> Result<Option<PermGroup>> {
        if !bela_ntheory::primetest::isprime(p) {
            return Err(Error::value("p must be a prime"));
        }
        let order = self.order();
        if !order.mod_floor(p).is_zero() {
            return Ok(Some(group(vec![self.identity()])));
        }
        let (pg, n) = is_p_group(self, p);
        if pg {
            return Ok(None);
        }
        if self.is_alt_sym(0.05, rng)? {
            let pu = p.to_usize().unwrap();
            return Ok(Some(group(self.sylow_alt_sym(pu)?)));
        }
        let orbs = orbits::orbits(self.degree, &self.gens);
        let pu = p.to_usize().unwrap_or(usize::MAX);
        if let Some(o) = orbs.iter().find(|o| o.len() % pu != 0 && o.len() != 1) {
            let pt = *set_order(o).last().unwrap();
            let mut g = group(orbits::stabilizer(self.degree, &self.gens, pt));
            return Ok(Some(g.sylow_subgroup(p, rng)?.unwrap_or(g)));
        }
        if !self.is_transitive(true) {
            let mut sorted = orbs.clone();
            sorted.sort_by_key(|o| o.len());
            let omega1 = set_order(&sorted.pop().unwrap());
            let mut omega2 = IntSet::from_ints(sorted[0].iter().copied());
            for o in &sorted {
                omega2.merge(&IntSet::from_ints(o.iter().copied()));
            }
            let mu = orbit_homomorphism(self, &omega1);
            let nu = orbit_homomorphism(self, &omega2.to_vec());
            return self.sylow_reduce(mu, nu, p, rng).map(Some);
        }
        let blocks = self.minimal_blocks(true, rng)?.unwrap_or_default();
        if blocks.len() > 1 {
            let mu = block_homomorphism(self, &blocks[0]);
            let nu = block_homomorphism(self, &blocks[1]);
            return self.sylow_reduce(mu, nu, p, rng).map(Some);
        } else if blocks.len() == 1 {
            let block = &blocks[0];
            if block.iter().any(|&e| e != 0) {
                let mut mu = block_homomorphism(self, block);
                if !is_p_group(mu.image()?, p).0 {
                    let mut im = mu.image()?.clone();
                    let mut s = im.sylow_subgroup(p, rng)?.unwrap_or(im);
                    let mut inv = mu.invert_subgroup(&mut s, rng)?;
                    return Ok(Some(inv.sylow_subgroup(p, rng)?.unwrap_or(inv)));
                }
            }
        }
        let mut g = self.random(rng)?;
        let mut g_order = order_of(&g);
        while !g_order.mod_floor(p).is_zero() || g_order.is_zero() {
            g = self.random(rng)?;
            g_order = order_of(&g);
        }
        let g = pow_big(&g, &(&g_order / p));
        if !order.mod_floor(&(p * p)).is_zero() {
            return Ok(Some(group(vec![g])));
        }
        let mut c = self
            .centralizer(&mut group(vec![g]))?
            .unwrap_or_else(|| self.clone());
        let pn = num_traits::pow(p.clone(), n as usize);
        while !c.order().mod_floor(&pn).is_zero() {
            let mut s = c.sylow_subgroup(p, rng)?.unwrap_or_else(|| c.clone());
            let s_order = s.order();
            let mut z = group(s.center()?);
            let mut pe = z.p_elements_group(p)?;
            let mut h = pe.random(rng)?;
            let mut c_h = self
                .centralizer(&mut group(vec![h]))?
                .unwrap_or_else(|| self.clone());
            // SymPy's `C_h.order() % p*s_order != 0`, i.e. (o % p)*s_order.
            while !(c_h.order().mod_floor(p) * &s_order).is_zero() {
                h = pe.random(rng)?;
                c_h = self
                    .centralizer(&mut group(vec![h]))?
                    .unwrap_or_else(|| self.clone());
            }
            c = c_h;
        }
        Ok(Some(c.sylow_subgroup(p, rng)?.unwrap_or(c)))
    }

    /// `_sylow_reduce(mu, nu)` for two homomorphisms with trivially
    /// intersecting kernels.
    fn sylow_reduce(
        &mut self,
        mut mu: PermHom,
        nu: PermHom,
        p: &BigInt,
        rng: &mut dyn Rand,
    ) -> Result<PermGroup> {
        let mut im = mu.image()?.clone();
        let mut q = im.sylow_subgroup(p, rng)?.unwrap_or(im);
        let mut q = mu.invert_subgroup(&mut q, rng)?;
        let mut nu = { nu }.restrict_to(&mut q)?;
        let mut im = nu.image()?.clone();
        let mut r = im.sylow_subgroup(p, rng)?.unwrap_or(im);
        nu.invert_subgroup(&mut r, rng)
    }
}
