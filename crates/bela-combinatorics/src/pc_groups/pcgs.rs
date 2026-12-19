//! Exponent vectors, depths and induced polycyclic sequences of a
//! collector (`exponent_vector`, `depth`, `leading_exponent`, `_sift`,
//! `induced_pcgs`, `constructive_membership_test`).

use super::{Collector, perm_to_free};
use crate::Result;
use crate::group::series::group;
use crate::perm::{self, Af};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

/// Solve `leading * coordinate = target (mod order)` exactly. A nonunit
/// leading exponent is allowed when the target lies in its cyclic subgroup.
/// Multiplying the two exponents instead can cycle forever (already in C5).
pub fn power_coordinate(
    leading: &BigInt,
    target: &BigInt,
    order: &BigInt,
) -> Result<Option<BigInt>> {
    if order.is_zero() {
        return Err(crate::Error::value("integer modulo by zero"));
    }
    let modulus = num_traits::Signed::abs(order);
    let gcd = leading.extended_gcd(&modulus);
    if !target.mod_floor(&gcd.gcd).is_zero() {
        return Ok(None);
    }
    Ok(Some(
        ((target / &gcd.gcd) * gcd.x).mod_floor(&(modulus / gcd.gcd)),
    ))
}

/// An element of `z` in `induced_pcgs`: SymPy's placeholder `1`, or a
/// permutation.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    One,
    Perm(Af),
}

impl Collector {
    /// `exponent_vector(element)`.
    pub fn exponent_vector(&self, element: &[usize]) -> Result<Vec<i64>> {
        let mut g = group(Vec::new());
        for x in &self.pcgs {
            let mut gens = vec![x.clone()];
            gens.extend(g.gens.clone());
            g = group(gens);
        }
        let mut gens = g.generator_product(element, true)?;
        gens.reverse();
        let m = perm_to_free(&self.pcgs);
        let mut w = crate::free_groups::Word::identity();
        for x in &gens {
            w = w.mul(&super::lookup(&m, x)?);
        }
        let word = self.collected_word(&w)?;
        let mut v = vec![0i64; self.pcgs.len()];
        for &(s, e) in &word.0 {
            v[s as usize] = e;
        }
        Ok(v)
    }

    /// `depth(element)`.
    pub fn depth(&self, element: &[usize]) -> Result<usize> {
        let v = self.exponent_vector(element)?;
        Ok(v.iter()
            .position(|&x| x != 0)
            .map_or(self.pcgs.len() + 1, |i| i + 1))
    }

    /// `leading_exponent(element)`.
    pub fn leading_exponent(&self, element: &[usize]) -> Result<Option<i64>> {
        let v = self.exponent_vector(element)?;
        let d = self.depth(element)?;
        if d != self.pcgs.len() + 1 {
            return Ok(Some(v[d - 1]));
        }
        Ok(None)
    }

    fn lead(&self, e: &[usize]) -> Result<i64> {
        self.leading_exponent(e)?.ok_or_else(|| {
            crate::Error::type_("unsupported operand type(s) for *: 'NoneType' and 'int'")
        })
    }

    /// `_sift(z, g)`.
    pub fn sift(&self, z: &[Slot], g: &[usize]) -> Result<Af> {
        let mut h = g.to_vec();
        let mut d = self.depth(&h)?;
        while d < self.pcgs.len() {
            let Slot::Perm(k) = &z[d - 1] else { break };
            // SymPy's `lead(h)*lead(k)**-1` is a float.
            let e = self.lead(&h)? as f64 * (self.lead(k)? as f64).powi(-1);
            let re = self.relative_order[d - 1] as f64;
            let e = e - re * (e / re).floor();
            h = perm::mul(&perm::pow(k, (-e) as i64), &h);
            d = self.depth(&h)?;
        }
        Ok(h)
    }

    /// `induced_pcgs(gens)`.
    pub fn induced_pcgs(&self, gens: &[Af]) -> Result<Vec<Af>> {
        let n = self.pcgs.len();
        let mut z = vec![Slot::One; n];
        let mut queue: std::collections::VecDeque<Af> = gens.iter().cloned().collect();
        while let Some(g) = queue.pop_front() {
            let h = self.sift(&z, &g)?;
            let d = self.depth(&h)?;
            if d <= n && z[d - 1] == Slot::One {
                let hi = perm::invert(&h);
                for s in &z {
                    if let Slot::Perm(x) = s {
                        let c = perm::mul(&perm::mul(&perm::mul(&hi, &perm::invert(x)), &h), x);
                        queue.push_back(c);
                    }
                }
                z[d - 1] = Slot::Perm(h);
            }
        }
        Ok(z.into_iter()
            .filter_map(|s| match s {
                Slot::Perm(p) => Some(p),
                Slot::One => None,
            })
            .collect())
    }

    /// `constructive_membership_test(ipcgs, g)`: coordinates if sifting
    /// leaves the identity, or `None` for a nonmember.
    pub fn constructive_membership_test(
        &self,
        ipcgs: &[Af],
        g: &[usize],
    ) -> Result<Option<Vec<i64>>> {
        let mut e = vec![0i64; ipcgs.len()];
        let mut h = g.to_vec();
        let mut d = self.depth(&h)?;
        for (i, x) in ipcgs.iter().enumerate() {
            while self.depth(x)? == d {
                let Some(f) = power_coordinate(
                    &BigInt::from(self.lead(x)?),
                    &BigInt::from(self.lead(&h)?),
                    &BigInt::from(self.relative_order[d - 1]),
                )?
                else {
                    return Ok(None);
                };
                let f = f
                    .to_i64()
                    .expect("coordinate bounded by i64 relative order");
                h = perm::mul(&perm::pow(x, -f), &h);
                e[i] = f;
                d = self.depth(&h)?;
            }
        }
        Ok(perm::is_identity(&h).then_some(e))
    }
}

#[cfg(test)]
#[path = "pcgs/coordinate_tests.rs"]
mod coordinate_tests;
