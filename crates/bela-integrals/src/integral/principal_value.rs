//! `Integral.principal_value()`: the Cauchy principal value of a definite
//! integral across the singularities of its integrand.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::build::compare::is_comparable;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};

use super::super::has_integral;
use super::{EvalKw, IntegralHints};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntegralPrincipalValueContext {
    /// `Integral.principal_value(**kwargs)` with the default method flags.
    fn integral_principal_value(&self, e: &Expr) -> Result<Expr>;
}

impl IntegralPrincipalValueContext for crate::Context {
    fn integral_principal_value(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        let limits = &e.args()[1..];
        if limits.len() != 1 || limits[0].args().len() != 3 {
            return Err(Error::InvalidArgument(
                "You need to insert a variable, lower_limit, and upper_limit correctly to calculate cauchy's principal value".into(),
            ));
        }
        let l = limits[0].args();
        let (x, a, b) = (&l[0], &l[1], &l[2]);
        let le = |p: &Expr, q: &Expr| {
            self.is_lt(q, p) == Some(false) && is_comparable(p) && is_comparable(q)
        };
        if !(is_comparable(a) && is_comparable(b) && le(a, b)) {
            return Err(Error::InvalidArgument(
                "The lower_limit must be smaller than or equal to the upper_limit to calculate cauchy's principal value. Also, a and b need to be comparable.".into(),
            ));
        }
        if a == b {
            return Ok(self.zero());
        }
        let r = self.dummy(Some("r"), &[], None)?;
        let f = &e.args()[0];
        // Those of `tan(x)` are finitely many only between two ends.
        let mut sing = self.singularities(f, x, &self.reals())?;
        let kind = crate::set_node::set_kind(&sing);
        if !matches!(kind, Some(Compound::FiniteSet | Compound::EmptySet)) {
            let interval = self.interval(a, b, false, false)?;
            sing = self.intersect2(&sing, &interval)?;
            if let Some(points) = crate::interval::finite_superset(self, &sing) {
                sing = self.finite_set(points, true)?;
            }
        }
        let sing: Vec<Expr> = match crate::set_node::set_kind(&sing) {
            Some(Compound::FiniteSet) => self.elements(&sing).to_vec(),
            Some(Compound::EmptySet) => vec![],
            _ => {
                return Err(Error::NotImplemented(format!(
                    "the singularities of {f} from {a} to {b}"
                )));
            }
        };
        let sing: Vec<Expr> = sing
            .into_iter()
            .filter(|s| is_comparable(s) && le(a, s) && le(s, b))
            .collect();
        for s in &sing {
            if s == a || s == b {
                return Err(Error::InvalidArgument(format!(
                    "The principal value is not defined in the given interval due to singularity at {}.",
                    crate::display::to_str(s)
                )));
            }
        }
        // Without a pole between finite ends it is the integral itself. The
        // difference of an antiderivative at the ends would miss its jumps.
        let is = |v: &Expr, s: Special| matches!(v.node(), Node::Special(t) if *t == s);
        if sing.is_empty() && !is(a, Special::NegativeInfinity) && !is(b, Special::Infinity) {
            let value = self.integral_doit(e, &IntegralHints::default())?;
            if value != self.nan() && !has_integral(&value) {
                return Ok(value);
            }
        }
        let big_f = self.integrate_kw(f, x, &EvalKw::default_kw(super::Conds::Piecewise))?;
        if has_integral(&big_f) {
            return Ok(e.clone());
        }
        let mut i = if is(a, Special::NegativeInfinity) && is(b, Special::Infinity) {
            let g = self.sub_(&big_f, &self.subs_(&big_f, x, &self.neg_(x))?);
            self.limit(&g, x, &self.oo(), "+")?
        } else {
            self.sub_(
                &self.limit(&big_f, x, b, "-")?,
                &self.limit(&big_f, x, a, "+")?,
            )
        };
        for s in &sing {
            let g = self.sub_(
                &self.subs_(&big_f, x, &self.sub_(s, &r))?,
                &self.subs_(&big_f, x, &self.add_(vec![s.clone(), r.clone()]))?,
            );
            i = self.add_(vec![i, self.limit(&g, &r, &self.zero(), "+")?]);
        }
        Ok(i)
    }
}
