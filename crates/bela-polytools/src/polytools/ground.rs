//! The ground-domain fallback of the binary polynomial functions
//! (`gcd`, `lcm`, `cofactors`, `gcdex`, `half_gcdex`, `invert`): when the
//! arguments have no generators (`PolificationFailed`), SymPy computes
//! `domain, (a, b) = construct_domain(exc.exprs)` and calls the domain's
//! method, a `NotImplementedError` becoming `ComputationFailed`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;
use num_rational::BigRational;
use bela_polys::domain::{Coef, Dom, PolyError};

use crate::error::Result;
use crate::expr::Expr;
use crate::poly::poly_err;

/// A domain method of two ground elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundOp {
    Gcd,
    Lcm,
    Cofactors,
    Gcdex,
    HalfGcdex,
    Invert,
}

/// `a % b` of two domain elements (Python's `%` on them).
fn modulo(dom: &Dom, a: &Coef, b: &Coef) -> std::result::Result<Coef, PolyError> {
    match (a, b) {
        (Coef::Int(x), Coef::Int(y)) => {
            if num_traits::Zero::is_zero(y) {
                return Err(PolyError::ZeroDivision);
            }
            Ok(Coef::Int(x.mod_floor(y)))
        }
        (Coef::Rat(x), Coef::Rat(y)) => {
            if num_traits::Zero::is_zero(y) {
                return Err(PolyError::ZeroDivision);
            }
            let q: BigRational = (x / y).floor();
            Ok(Coef::Rat(x - q * y))
        }
        _ => dom.rem(a, b),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsGroundContext {
    /// `construct_domain([a, b])` and the domain's `op`, as SymPy's
    /// expressions; `None` when the domain does not implement it.
    fn ground_binary(&self, op: GroundOp, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>>;
}

impl PolytoolsGroundContext for crate::Context {
    fn ground_binary(&self, op: GroundOp, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>> {
        let (dom, cs) = self.construct_domain(&[a.clone(), b.clone()])?;
        let (x, y) = (&cs[0], &cs[1]);
        let r = (|| -> std::result::Result<Vec<Coef>, PolyError> {
            Ok(match op {
                GroundOp::Gcd => vec![dom.try_gcd(x, y)?],
                GroundOp::Lcm => vec![dom.try_lcm(x, y)?],
                GroundOp::Cofactors => {
                    let h = dom.try_gcd(x, y)?;
                    let cff = dom.quo(x, &h)?;
                    let cfg = dom.quo(y, &h)?;
                    vec![h, cff, cfg]
                }
                GroundOp::Gcdex => {
                    let (s, t, h) = dom.gcdex(x, y)?;
                    vec![s, t, h]
                }
                GroundOp::HalfGcdex => {
                    let (s, _, h) = dom.gcdex(x, y)?;
                    vec![s, h]
                }
                // `Ring.invert`: `s % b` when the gcd is one.
                GroundOp::Invert => {
                    let (s, _, h) = dom.gcdex(x, y)?;
                    if !dom.is_one(&h) {
                        return Err(PolyError::NotInvertible);
                    }
                    vec![modulo(&dom, &s, y)?]
                }
            })
        })();
        match r {
            Ok(v) => Ok(Some(
                v.iter()
                    .map(|c| crate::poly::dom_coef_to_expr(self, c, &dom))
                    .collect(),
            )),
            Err(PolyError::NotImplemented(_)) => Ok(None),
            Err(PolyError::ZeroDivision) => Err(crate::error::Error::ZeroDivision(
                "integer division or modulo by zero".into(),
            )),
            Err(e) => Err(poly_err(e)),
        }
    }
}
