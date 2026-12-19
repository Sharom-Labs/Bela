//! Homomorphisms between permutation groups (the permutation-group case
//! of SymPy's `GroupHomomorphism`): images, kernels, preimages, and the
//! homomorphisms given by the action on an orbit or on a block system.

use num_traits::One as _;

use super::PermGroup;
use super::dict::OrdDict;
use super::named::symmetric_group;
use super::series::group;
use crate::perm::{self, Af};
use crate::pyset::{IntSet, perm_set};
use crate::{Error, Rand, Result};

/// A homomorphism given by the images of the domain's generators.
#[derive(Clone, Debug)]
pub struct PermHom {
    pub domain: PermGroup,
    pub codomain: PermGroup,
    pub images: OrdDict<Af, Af>,
    inverses: Option<OrdDict<Af, Af>>,
    kernel: Option<PermGroup>,
    image: Option<PermGroup>,
}

impl PermHom {
    pub fn new(domain: PermGroup, codomain: PermGroup, images: OrdDict<Af, Af>) -> PermHom {
        PermHom {
            domain,
            codomain,
            images,
            inverses: None,
            kernel: None,
            image: None,
        }
    }

    /// `image()`: the subgroup of the codomain the generators map onto
    /// (generated in the order of a Python set of the images).
    pub fn image(&mut self) -> Result<&mut PermGroup> {
        if self.image.is_none() {
            let values: Vec<Af> = perm_set(self.images.values().cloned())
                .iter()
                .cloned()
                .collect();
            for v in &values {
                if !self.codomain.contains(v, true)? {
                    return Err(Error::value(
                        "The group does not contain the supplied generators",
                    ));
                }
            }
            self.image = Some(group(values));
        }
        Ok(self.image.as_mut().unwrap())
    }

    fn invs(&mut self) -> Result<OrdDict<Af, Af>> {
        let mut inverses: OrdDict<Af, Af> = OrdDict::new();
        for (k, v) in self.images.items() {
            if !(inverses.contains(v) || perm::is_identity(v)) {
                inverses.insert(v.clone(), k.clone());
            }
        }
        let identity = self.domain.identity();
        let image = self.image()?;
        let gens = image.strong_gens();
        for g in gens {
            if inverses.contains(&g) || perm::is_identity(&g) {
                continue;
            }
            let mut w = identity.clone();
            let mut parts = image
                .strong_gens_slp
                .get(&g)
                .cloned()
                .ok_or_else(|| Error::value("strong generator without a word"))?;
            parts.reverse();
            for s in parts {
                w = match inverses.get(&s) {
                    Some(x) => perm::mul(&w, x),
                    None => {
                        let x = inverses
                            .get(&perm::invert(&s))
                            .ok_or_else(|| Error::value("KeyError"))?;
                        perm::mul(&w, &perm::invert(x))
                    }
                };
            }
            inverses.insert(g, w);
        }
        Ok(inverses)
    }

    /// `invert(g)`: an element of the domain mapping to `g`.
    pub fn invert(&mut self, g: &[usize]) -> Result<Af> {
        if self.inverses.is_none() {
            self.inverses = Some(self.invs()?);
        }
        let mut gens = self.image()?.generator_product(g, false)?;
        gens.reverse();
        let inverses = self.inverses.as_ref().unwrap();
        let mut w = self.domain.identity();
        for s in gens {
            if perm::is_identity(&s) {
                continue;
            }
            w = match inverses.get(&s) {
                Some(x) => perm::mul(&w, x),
                None => {
                    let x = inverses
                        .get(&perm::invert(&s))
                        .ok_or_else(|| Error::value("KeyError"))?;
                    perm::mul(&w, &perm::invert(x))
                }
            };
        }
        Ok(w)
    }

    /// `self(elem)`.
    pub fn apply(&mut self, elem: &[usize]) -> Result<Af> {
        if !self.domain.contains(elem, true)? {
            return Err(Error::value(
                "The supplied element does not belong to the domain",
            ));
        }
        if perm::is_identity(elem) {
            return Ok(self.codomain.identity());
        }
        let mut value = self.codomain.identity();
        for g in self.domain.generator_product(elem, true)? {
            value = match self.images.get(&g) {
                Some(x) => perm::mul(x, &value),
                None => {
                    let x = self
                        .images
                        .get(&perm::invert(&g))
                        .ok_or_else(|| Error::value("KeyError"))?;
                    perm::mul(&perm::invert(x), &value)
                }
            };
        }
        Ok(value)
    }

    /// `kernel()`.
    pub fn kernel(&mut self, rng: &mut dyn Rand) -> Result<PermGroup> {
        if self.kernel.is_none() {
            let g_order = self.domain.order();
            let mut gens: Vec<Af> = Vec::new();
            let mut k = group(vec![self.domain.identity()]);
            let i = self.image()?.order();
            while k.order() * &i != g_order {
                let r = self.domain.random(rng)?;
                let im = self.apply(&r)?;
                let x = perm::mul(&r, &perm::invert(&self.invert(&im)?));
                if !k.contains(&x, true)? {
                    gens.push(x);
                    k = group(gens.clone());
                }
            }
            self.kernel = Some(k);
        }
        Ok(self.kernel.clone().unwrap())
    }

    /// `restrict_to(H)`.
    pub fn restrict_to(&mut self, h: &mut PermGroup) -> Result<PermHom> {
        if !h.is_subgroup(&mut self.domain, true)? {
            return Err(Error::value("Given H is not a subgroup of the domain"));
        }
        let mut images = OrdDict::new();
        for g in h.gens.clone() {
            let v = self.apply(&g)?;
            images.insert(g, v);
        }
        Ok(PermHom::new(h.clone(), self.codomain.clone(), images))
    }

    /// `invert_subgroup(H)`: the preimage of a subgroup of the image.
    pub fn invert_subgroup(&mut self, h: &mut PermGroup, rng: &mut dyn Rand) -> Result<PermGroup> {
        let mut image = self.image()?.clone();
        if !h.is_subgroup(&mut image, true)? {
            return Err(Error::value("Given H is not a subgroup of the image"));
        }
        let mut gens: Vec<Af> = Vec::new();
        let mut p = group(vec![image.identity()]);
        for hg in h.gens.clone() {
            let h_i = self.invert(&hg)?;
            if !p.contains(&h_i, true)? {
                gens.push(h_i.clone());
                p = group(gens.clone());
            }
            for k in self.kernel(rng)?.gens {
                let kh = perm::mul(&k, &h_i);
                if !p.contains(&kh, true)? {
                    gens.push(kh);
                    p = group(gens.clone());
                }
            }
        }
        Ok(p)
    }

    /// `is_trivial()`.
    pub fn is_trivial(&mut self) -> Result<bool> {
        Ok(self.image()?.order().is_one())
    }
}

/// `orbit_homomorphism(group, omega)`: the action on the points `omega`
/// (in the given order).
pub fn orbit_homomorphism(g: &mut PermGroup, omega: &[usize]) -> PermHom {
    let codomain = symmetric_group(omega.len());
    let identity = codomain.identity();
    let mut images = OrdDict::new();
    for x in &g.gens {
        let a: Af = omega
            .iter()
            .map(|&o| omega.iter().position(|&w| w == x[o]).unwrap())
            .collect();
        images.insert(x.clone(), perm::mul(&identity, &a));
    }
    g.schreier_sims_with_base(Some(omega));
    let stabs = g.basic_stabilizers();
    let mut h = PermHom::new(g.clone(), codomain, images);
    h.kernel = Some(if stabs.len() > omega.len() {
        group(stabs[omega.len()].clone())
    } else {
        group(vec![g.identity()])
    });
    h
}

/// `block_homomorphism(group, blocks)`: the action on a block system
/// (`blocks[i]` the representative of `i`'s block).
pub fn block_homomorphism(g: &PermGroup, blocks: &[usize]) -> PermHom {
    let n = blocks.len();
    let mut p = Vec::new();
    let mut b = vec![0usize; n];
    for i in 0..n {
        if blocks[i] == i {
            b[i] = p.len();
            p.push(i);
        }
    }
    for i in 0..n {
        b[i] = b[blocks[i]];
    }
    let m = p.len();
    let codomain = symmetric_group(m);
    let mut images = OrdDict::new();
    for x in &g.gens {
        let a: Af = (0..m).map(|i| b[x[p[i]]]).collect();
        images.insert(x.clone(), a);
    }
    PermHom::new(g.clone(), codomain, images)
}

/// The points of a Python set built from `orbit`, in iteration order.
pub fn set_order(orbit: &[usize]) -> Vec<usize> {
    IntSet::from_ints(orbit.iter().copied()).to_vec()
}
