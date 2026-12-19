//! `line_integrate(field, curve, vars)`: the integral of a field along a
//! `Curve`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::ext::families::GEOM;

use super::IntegralHints;

fn value_err(m: &str) -> Error {
    Error::InvalidArgument(m.into())
}

/// `isinstance(e, Curve)`: `sympy.geometry`'s `Curve` has no subclasses.
fn is_curve(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Ext(h), _) if h.family == GEOM && h.name() == "Curve")
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LineintegralsContext {
    /// `line_integrate(field, curve, vars)`: `field` along `curve`, whose
    /// coordinates are `vars`.
    fn line_integrate(&self, field: &Expr, curve: &Expr, vars: &[Expr]) -> Result<Expr>;
}

impl LineintegralsContext for crate::Context {
    fn line_integrate(&self, field: &Expr, curve: &Expr, vars: &[Expr]) -> Result<Expr> {
        if field.is_zero() {
            return Err(value_err(
                "Expecting function specifying field as first argument.",
            ));
        }
        if !is_curve(curve) {
            return Err(value_err("Expecting Curve entity as second argument."));
        }
        let functions = curve.args()[0].args();
        let limits = &curve.args()[1];
        let t = &limits.args()[0];
        if functions.len() != vars.len() {
            return Err(value_err(
                "Field variable size does not match curve dimension.",
            ));
        }
        if vars.contains(t) {
            return Err(value_err("Curve parameter clashes with field parameters."));
        }
        let mut ft = field.clone();
        let mut dldt = self.integer(0);
        for (var, f) in vars.iter().zip(functions) {
            let dn = crate::diff::diff(f, t)?;
            dldt = self.add([dldt, self.mul([dn.clone(), dn])?])?;
            ft = self.subs(&ft, var, f)?;
        }
        let ft = self.mul([ft, self.sqrt(&dldt)?])?;
        let integral = self.integral_(&ft, vec![limits.clone()])?;
        let hints = IntegralHints {
            deep: false,
            ..Default::default()
        };
        self.integral_doit(&integral, &hints)
    }
}
