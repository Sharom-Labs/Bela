//! The host side of `MonogenicFiniteExtension` (`bela_polys::finext`):
//! making the extension of a `Poly` modulus.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::finext::FinExtDom;

use crate::Result;
use crate::error::Error;
use crate::poly::{Poly, expr_gen, poly_err};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FinextContext {
    /// `FiniteExtension(mod)`: the modulus, univariate, made monic
    /// (`mod.monic(auto=False)`).
    fn finite_extension(&self, f: &Poly) -> Result<Arc<FinExtDom>>;
    /// `K.modulus`: the monic modulus as a `Poly`.
    fn finite_extension_modulus(&self, e: &FinExtDom) -> Poly;
}

impl FinextContext for crate::Context {
    fn finite_extension(&self, f: &Poly) -> Result<Arc<FinExtDom>> {
        if f.gens.len() != 1 {
            return Err(Error::Type("modulus must be a univariate Poly".into()));
        }
        let modulus = bela_polys::densetools::dup_monic(f.rep.leaf(), &f.dom).map_err(poly_err)?;
        let monic = self.poly_per(f, bela_polys::densebasic::Dmp::L(modulus.clone()));
        Ok(Arc::new(FinExtDom {
            modulus,
            dom: f.dom.clone(),
            symbol: expr_gen(&f.gens[0]),
            mod_str: crate::display::to_str(&self.poly_as_expr(&monic)),
        }))
    }
    fn finite_extension_modulus(&self, e: &FinExtDom) -> Poly {
        Poly {
            rep: bela_polys::densebasic::Dmp::L(e.modulus.clone()),
            gens: vec![crate::poly::gen_expr(&e.symbol)],
            dom: e.dom.clone(),
        }
    }
}
