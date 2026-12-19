//! Polynomial stages used by kernel relational simplification.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait KernelServicesContext {
    fn polytools_gcd_seq(&self, seq: &[Expr]) -> Result<Expr>;
}

impl KernelServicesContext for crate::Context {
    fn polytools_gcd_seq(&self, seq: &[Expr]) -> Result<Expr> {
        // `try_non_polynomial_gcd`: numbers of a numerical domain (a Float
        // makes it `RR`, where the gcd is 1.0).
        if let Some(g) = self.numeric_gcd_list(seq, true)? {
            return Ok(g);
        }
        let polys = self.parallel_poly_from_expr_opts(seq, &crate::options::PolyOpts::default())?;
        // gcd for domain Q[irrational] (purely algebraic irrational)
        if polys.is_ok()
            && let Some(g) = self.algebraic_gcd_list_shortcut(seq, true)?
        {
            return Ok(g);
        }
        // The gcd of the polynomials in their common domain: a Float
        // coefficient makes it RR, whose one is 1.0.
        if let Ok(ps) = polys {
            let Some((first, rest)) = ps.split_first() else {
                return Ok(self.zero());
            };
            let u = first.gens.len() - 1;
            let mut rep = first.rep.clone();
            for p in rest {
                rep = bela_polys::euclidtools::dmp_gcd(&rep, &p.rep, u, &first.dom)
                    .map_err(crate::poly::poly_err)?;
                if bela_polys::densebasic::dmp_one_p(&rep, u, &first.dom) {
                    break;
                }
            }
            return Ok(self.poly_as_expr(&self.poly_per(first, rep)));
        }
        let mut it = seq.iter();
        let Some(first) = it.next() else {
            return Ok(self.zero());
        };
        let mut g = first.clone();
        for e in it {
            g = self.poly_gcd(&g, e, &[])?;
            if g.is_one() {
                break;
            }
        }
        Ok(g)
    }
}
