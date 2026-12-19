//! Ideals of the old polynomial rings and their quotients
//! (`sympy.polys.agca.ideals.ModuleImplementedIdeal`): an ideal of `R` is
//! a submodule of `R**1`.

use std::sync::Arc;

use super::module::{Input, Module, Vector, value_error};
use crate::domain::{Coef, Dom, PResult};

/// `R.ideal(*gens)`.
pub fn ideal(ring: &Dom, gens: Vec<Coef>) -> PResult<Arc<Module>> {
    let f = Module::free_module(ring, 1)?;
    Module::submodule_of(&f, gens.into_iter().map(|g| vec![g]).collect(), None)
}

/// The ideal's generators.
pub fn ideal_gens(i: &Module) -> Vec<Coef> {
    i.gens().iter().map(|g| g[0].clone()).collect()
}

/// `I._check_ideal(J)`: both ideals of one ring.
pub fn check(i: &Module, j: &Module) -> PResult<()> {
    if i.ring != j.ring {
        return Err(value_error("J must be an ideal of the same ring"));
    }
    Ok(())
}

/// `I.contains(x)`.
pub fn contains(i: &Arc<Module>, x: Coef) -> PResult<bool> {
    i.contains(Input::Seq(vec![x]))
}

/// `I.subset(J)` for an ideal `J`: `J` contained in `I`.
pub fn contains_ideal(i: &Arc<Module>, j: &Arc<Module>) -> PResult<bool> {
    i.is_submodule(j)
}

/// `I == J`.
pub fn equals(i: &Arc<Module>, j: &Arc<Module>) -> PResult<bool> {
    if i.ring != j.ring {
        return Ok(false);
    }
    Ok(i.is_submodule(j)? && j.is_submodule(i)?)
}

/// `I.union(J)` (`I + J`).
pub fn union(i: &Arc<Module>, j: &Arc<Module>) -> PResult<Arc<Module>> {
    check(i, j)?;
    i.union(j)
}

/// `I.product(J)` (`I*J`).
pub fn product(i: &Arc<Module>, j: &Arc<Module>) -> PResult<Arc<Module>> {
    check(i, j)?;
    let ops = i.ops();
    let mut gens: Vec<Vector> = vec![];
    for x in ideal_gens(i) {
        for y in ideal_gens(j) {
            gens.push(vec![ops.mul(&x, &y)?]);
        }
    }
    i.submodule(gens, None)
}

/// `I.intersect(J)`.
pub fn intersect(i: &Arc<Module>, j: &Arc<Module>) -> PResult<Arc<Module>> {
    check(i, j)?;
    Ok(i.intersect(j)?.0)
}

/// `I.quotient(J)`.
pub fn quotient(i: &Arc<Module>, j: &Arc<Module>) -> PResult<Arc<Module>> {
    check(i, j)?;
    Ok(i.module_quotient(j, false)?.0)
}

/// `I.is_whole_ring()`.
pub fn is_whole_ring(i: &Arc<Module>) -> PResult<bool> {
    i.is_full_module()
}

/// `I**n` (`IntegerPowerable.__pow__`).
pub fn pow(i: &Arc<Module>, n: usize) -> PResult<Arc<Module>> {
    match n {
        0 => ideal(&i.ring, vec![i.ring.one()]),
        1 => product(i, &ideal(&i.ring, vec![i.ring.one()])?),
        _ => {
            let mut p = i.clone();
            let mut r: Option<Arc<Module>> = None;
            let bits: Vec<bool> = (0..usize::BITS - n.leading_zeros())
                .map(|b| n >> b & 1 == 1)
                .collect();
            for (k, &bit) in bits.iter().enumerate() {
                if bit {
                    r = Some(match r {
                        None => p.clone(),
                        Some(r) => product(&r, &p)?,
                    });
                }
                if k + 1 < bits.len() {
                    p = product(&p, &p)?;
                }
            }
            Ok(r.expect("a nonzero power"))
        }
    }
}

/// `I.in_terms_of_generators(e)`.
pub fn in_terms_of_generators(i: &Arc<Module>, e: Coef) -> PResult<Vector> {
    i.in_terms_of_generators(&vec![e])
}

/// `I.reduce_element(x, NF)`.
pub fn reduce_element(i: &Arc<Module>, x: Coef, nf: Option<super::submodule::Nf>) -> PResult<Coef> {
    Ok(i.reduce_element(&vec![x], nf)?.remove(0))
}
