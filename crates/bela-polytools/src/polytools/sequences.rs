//! `Poly.sturm()` and `Poly.gff_list()`: Sturm sequences and the greatest
//! factorial factorization of univariate polys.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic::Dmp;

use crate::Result;
use crate::error::Error;
use crate::poly::{Poly, poly_err};

fn univariate(p: &Poly) -> Result<()> {
    if p.gens.len() == 1 {
        Ok(())
    } else {
        // `DMP._strict_univariate` (`ValueError`).
        Err(Error::InvalidArgument(
            "univariate polynomial expected".into(),
        ))
    }
}

fn with_rep(p: &Poly, rep: Dmp) -> Poly {
    Poly {
        rep,
        gens: p.gens.clone(),
        dom: p.dom.clone(),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsSequencesContext {
    /// `f.rep.sturm()`: the Sturm sequence of `f` (over a field).
    fn poly_sturm(&self, f: &Poly) -> Result<Vec<Poly>>;
    /// `f.rep.gff_list()`: the greatest factorial factorization.
    fn poly_gff_list(&self, f: &Poly) -> Result<Vec<(Poly, usize)>>;
}

impl PolytoolsSequencesContext for crate::Context {
    fn poly_sturm(&self, f: &Poly) -> Result<Vec<Poly>> {
        univariate(f)?;
        let seq = bela_polys_roots::bounds::dup_sturm(f.rep.leaf(), &f.dom).map_err(poly_err)?;
        Ok(seq.into_iter().map(|g| with_rep(f, Dmp::L(g))).collect())
    }
    fn poly_gff_list(&self, f: &Poly) -> Result<Vec<(Poly, usize)>> {
        univariate(f)?;
        let fs = bela_polys::sqfreetools::dup_gff_list(f.rep.leaf(), &f.dom).map_err(poly_err)?;
        Ok(fs
            .into_iter()
            .map(|(g, k)| (with_rep(f, Dmp::L(g)), k))
            .collect())
    }
}
