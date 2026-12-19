//! SymPy's `Poly` class (`sympy/polys/polytools.py`): construction from an
//! expression with generators and an optional domain, printing, and the
//! methods over the dense representation.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::densearith as da;
use bela_polys::densebasic as db;
use bela_polys::densetools as dt;
use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys::euclidtools as eu;
use bela_polys::fields::SFrac;
use bela_polys::rings::{PolyRing, SPoly};
use bela_polys::sqfreetools as sq;

use super::poly::{Poly, expr_gen, expr_to_coef, monom_usize, poly_err};
use crate::Result;
use crate::display::{to_str_atom_paren, to_str_with};
use crate::error::Error;
use crate::expr::{Expr, Node};
use crate::number::Number;

pub mod arithmetic;
pub mod division;
pub mod domain_conversion;
pub mod factorization;
pub mod gcd;
pub mod representation;
pub mod resultants;
pub mod transforms;

/// A ground domain named in a [`DomainSpec`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum Ground {
    ZZ,
    QQ,
    ZZ_I,
    QQ_I,
    /// `RealField(prec)`.
    RR(i64),
    /// `ComplexField(prec)`.
    CC(i64),
    /// `FiniteField(p, symmetric)`.
    FF(u64, bool),
}

impl Ground {
    fn dom(self) -> Dom {
        match self {
            Ground::ZZ => Dom::ZZ,
            Ground::QQ => Dom::QQ,
            Ground::ZZ_I => Dom::ZZ_I,
            Ground::QQ_I => Dom::QQ_I,
            Ground::RR(p) => Dom::RR(p),
            Ground::CC(p) => Dom::CC(p),
            Ground::FF(p, sym) => Dom::FF(std::sync::Arc::new(bela_polys::ff::FFDom::new(
                p.into(),
                sym,
            ))),
        }
    }
}

/// A domain named by the user (`domain='ZZ[y]'`), with its generators
/// already parsed.
#[derive(Clone, Debug)]
pub enum DomainSpec {
    Ground(Ground),
    EX,
    /// `K[gens]`.
    Poly(Ground, Vec<Expr>),
    /// `K(gens)`.
    Frac(Ground, Vec<Expr>),
}

pub use crate::order::type_repr::class_type_repr as sympy_type_repr;

fn coerce(msg: String) -> Error {
    Error::Polynomial(format!("CoercionFailed: {msg}"))
}

#[cfg(test)]
#[path = "poly_api/owned_add_tests.rs"]
mod owned_add_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiContext {
    /// `f.as_poly(*gens)`: `None` when `f` isn't a polynomial in `gens`.
    fn as_poly_opt(&self, f: &Expr, gens: &[Expr]) -> Result<Option<Poly>>;
    /// `Poly(expr, *gens, domain=...)`.
    fn poly_new(&self, e: &Expr, gens: &[Expr], domain: Option<&DomainSpec>) -> Result<Poly>;
    /// `Poly(expr, *gens, domain=..., field=...)`.
    fn poly_new_opt(
        &self,
        e: &Expr,
        gens: &[Expr],
        domain: Option<&DomainSpec>,
        field: bool,
    ) -> Result<Poly>;
    /// `Poly(expr, *gens, domain=dom)` for a domain.
    fn poly_new_dom(&self, e: &Expr, gens: &[Expr], dom: &Dom) -> Result<Poly>;
    /// `Poly._from_dict` for a dense representation over `dom`.
    fn poly_with(&self, rep: db::Dmp, gens: Vec<Expr>, dom: Dom) -> Poly;
    /// `parallel_poly_from_expr(exprs, *gens)`: `None` when the
    /// expressions have no generators (`PolificationFailed`).
    fn parallel_polys(&self, exprs: &[Expr], gens: &[Expr]) -> Result<Option<Vec<Poly>>>;
}

impl PolyApiContext for crate::Context {
    fn as_poly_opt(&self, f: &Expr, gens: &[Expr]) -> Result<Option<Poly>> {
        match self.poly_from_expr(f, gens) {
            Ok(Ok(p)) => Ok(Some(p)),
            Ok(Err(_)) | Err(Error::Polynomial(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn poly_new(&self, e: &Expr, gens: &[Expr], domain: Option<&DomainSpec>) -> Result<Poly> {
        self.poly_new_opt(e, gens, domain, false)
    }
    fn poly_new_opt(
        &self,
        e: &Expr,
        gens: &[Expr],
        domain: Option<&DomainSpec>,
        field: bool,
    ) -> Result<Poly> {
        let Some(spec) = domain else {
            let opts = crate::options::PolyOpts {
                field,
                ..crate::options::PolyOpts::with_gens(gens)
            };
            return self.poly_new_opts(e, &opts);
        };
        self.poly_new_dom(e, gens, &self.domain_of(spec))
    }
    fn poly_new_dom(&self, e: &Expr, gens: &[Expr], dom: &Dom) -> Result<Poly> {
        self.poly_nc_check(&[], gens)?;
        let dom = dom.clone();
        // `_dict_from_expr`: the commutativity check, then one expansion.
        self.poly_nc_exprs(std::slice::from_ref(e))?;
        let ex = self.poly_expand(e);
        let (reps, gens) = if gens.is_empty() {
            let (r, g) = self.parallel_dict_no_gens(std::slice::from_ref(&ex));
            (r, g)
        } else {
            (
                self.parallel_dict_if_gens_dense(std::slice::from_ref(&ex), gens)?,
                gens.to_vec(),
            )
        };
        if gens.is_empty() {
            return Err(Error::Polynomial(
                "GeneratorsNeeded: Cannot initialize from 'dict' without generators".into(),
            ));
        }
        let mut terms = vec![];
        for (m, c) in reps.into_iter().next().unwrap() {
            terms.push((monom_usize(&m), self.domain_convert_expr(&c, &dom)?));
        }
        Ok(Poly {
            rep: db::dmp_from_dict(&terms, gens.len() - 1, &dom),
            gens,
            dom,
        })
    }
    fn poly_with(&self, rep: db::Dmp, gens: Vec<Expr>, dom: Dom) -> Poly {
        Poly { rep, gens, dom }
    }
    fn parallel_polys(&self, exprs: &[Expr], gens: &[Expr]) -> Result<Option<Vec<Poly>>> {
        Ok(self.parallel_poly_from_expr(exprs, gens)?.ok())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyApiContextInternal {
    fn lev(p: &Poly) -> usize;
}

impl PolyApiContextInternal for crate::Context {
    fn lev(p: &Poly) -> usize {
        p.gens.len() - 1
    }
}
