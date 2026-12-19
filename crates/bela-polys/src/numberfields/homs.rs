//! Homomorphisms of modules (`ModuleHomomorphism`, `InnerEndomorphism`,
//! `EndomorphismRing.represent`) and `find_min_poly`.

use std::sync::Arc;

use num_bigint::BigInt;
use num_traits::{One as _, Zero as _};

use super::modules::{ModElt, Module, from_columns};
use super::{NFError, NFResult};
use crate::domain::{Coef, Dom};
use crate::ff::FFDom;
use crate::matrices::{DMat, Rep};

type Z = BigInt;

/// `GF(p)`, symmetric.
pub fn ff(p: &Z) -> Dom {
    Dom::FF(Arc::new(FFDom::new(p.clone(), true)))
}

/// `phi.matrix(modulus)`: the columns are the images of the domain's basis
/// elements, represented in the codomain (`column`), over `ZZ` or `GF(p)`.
pub fn hom_matrix(
    domain: &Arc<Module>,
    rows: usize,
    column: &mut dyn FnMut(&ModElt) -> NFResult<Vec<Z>>,
    modulus: Option<&Z>,
) -> NFResult<DMat> {
    let cols = Module::basis_elements(domain)
        .iter()
        .map(&mut *column)
        .collect::<NFResult<Vec<_>>>()?;
    let m = from_columns(&cols, rows);
    match modulus {
        Some(p) if !p.is_zero() => Ok(m.convert_to(&ff(p))?),
        _ => Ok(m),
    }
}

/// `phi.kernel(modulus)`: the submodule of the domain spanned by the
/// nullspace of the matrix.
pub fn hom_kernel(domain: &Arc<Module>, m: DMat, modulus: Option<&Z>) -> NFResult<Arc<Module>> {
    let r = Rep::Dense(m);
    let r = if modulus.is_none() {
        r.convert_to(&Dom::QQ)?
    } else {
        r
    };
    let k = r.nullspace(false)?.convert_to(&Dom::ZZ)?.transpose();
    Module::submodule_from_matrix(domain, k.to_dense(), Z::one())
}

/// The images of `C`'s basis under multiplication by `multiplier`,
/// represented in `C` (the columns of `InnerEndomorphism(C, a).matrix()`).
pub fn inner_columns(c: &Arc<Module>, multiplier: &ModElt) -> NFResult<Vec<Vec<Z>>> {
    Module::basis_elements(c)
        .iter()
        .map(|e| {
            let p = multiplier.mul(e)?;
            Module::represent(c, &p)
        })
        .collect()
}

/// `E.represent(InnerEndomorphism(C, a))`: the columns stacked into one.
pub fn endomorphism_vector(c: &Arc<Module>, multiplier: &ModElt) -> NFResult<Vec<Z>> {
    Ok(inner_columns(c, multiplier)?
        .into_iter()
        .flatten()
        .collect())
}

/// A column of a module element over `dom` (`elt.column(domain)`).
fn column_in(e: &ModElt, dom: &Dom) -> NFResult<Vec<Coef>> {
    e.col
        .iter()
        .map(|c| Ok(dom.convert_from(&Coef::Int(c.clone()), &Dom::ZZ)?))
        .collect()
}

/// A particular solution of `A x = b` over a field, if there is one.
fn solve(cols: &[Vec<Coef>], b: &[Coef], dom: &Dom) -> NFResult<Option<Vec<Coef>>> {
    let n = b.len();
    let k = cols.len();
    let a: Vec<Vec<Coef>> = (0..n)
        .map(|i| {
            let mut r: Vec<Coef> = cols.iter().map(|c| c[i].clone()).collect();
            r.push(b[i].clone());
            r
        })
        .collect();
    let m = Rep::Dense(DMat::new(a, n, k + 1, dom.clone()));
    let (r, pivots) = crate::matrices::rref::rref(&m, "auto")?;
    if pivots.last() == Some(&k) {
        return Ok(None);
    }
    let r = r.to_dense();
    let mut x = vec![dom.zero(); k];
    for (i, &j) in pivots.iter().enumerate() {
        x[j] = r.a[i][k].clone();
    }
    Ok(Some(x))
}

/// `find_min_poly(alpha, domain, powers=powers)`: the coefficients of the
/// minimal polynomial (highest degree first, over `dom`) and the powers of
/// `alpha` computed on the way.
pub fn find_min_poly(alpha: &ModElt, dom: &Dom) -> NFResult<(Option<Vec<Coef>>, Vec<ModElt>)> {
    let r = &alpha.module;
    if !Module::starts_with_unity(r)? {
        return Err(NFError::MissingUnity(
            "alpha must belong to finitely generated ring with unity.".into(),
        ));
    }
    let one = Module::basis_element(r, 0);
    let mut powers = vec![one.clone()];
    let mut cols = vec![column_in(&one, dom)?];
    let mut ak = alpha.clone();
    for _ in 1..=r.n {
        powers.push(ak.clone());
        let akc = column_in(&ak, dom)?;
        match solve(&cols, &akc, dom)? {
            None => {
                cols.push(akc);
                ak = ak.mul(alpha)?;
            }
            Some(x) => {
                let mut coeffs = vec![dom.one()];
                coeffs.extend(x.iter().rev().map(|c| dom.neg(c)));
                return Ok((Some(coeffs), powers));
            }
        }
    }
    Ok((None, powers))
}
