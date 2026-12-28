//! The recursive Mellin transform method of `_rewrite_single`
//! (`sympy/integrals/meijerint.py`): the Mellin transform of `f`, computed
//! by meijerint's two-G integral theorem (`_meijerint_definite_4` with
//! `only_double=True`), inverted as a G function by `_rewrite_gamma`; on
//! failure, the same for `f(a*x)` (analytic continuation in `a`).
//!
//! The transforms themselves are `crate::transforms`.
//!
//! Ported from SymPy 1.14 (`meijerint.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod double;

use super::super::has;
use super::rewrite::get_coeff_exp;
use super::*;
use crate::error::Error;
use crate::transforms::{TErr, TResult};

thread_local! {
    /// `_dummies`: one dummy per (name, token).
    static DUMMIES: std::cell::RefCell<Vec<((String, String), Expr)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `_dummy_(name, token, **kwargs)`.
pub(crate) fn dummy_(
    c: &Context,
    name: &str,
    token: &str,
    assumptions: &[(crate::assume::Fact, bool)],
) -> Result<Expr> {
    let key = (name.to_string(), token.to_string());
    if let Some(d) = DUMMIES.with_borrow(|v| {
        v.iter()
            .find(|(k, d)| *k == key && c.owns(d))
            .map(|(_, d)| d.clone())
    }) {
        return Ok(d);
    }
    let d = c.dummy(Some(name), assumptions, None)?;
    DUMMIES.with_borrow_mut(|v| {
        v.retain(|(k, _)| *k != key);
        v.push((key, d.clone()));
    });
    Ok(d)
}

/// `_dummy(name, token, expr, **kwargs)`.
pub(crate) fn dummy(
    c: &Context,
    name: &str,
    token: &str,
    expr: &Expr,
    assumptions: &[(crate::assume::Fact, bool)],
) -> Result<Expr> {
    let d = dummy_(c, name, token, assumptions)?;
    if c.free_symbols(expr).contains(&d) {
        return c.dummy(Some(name), assumptions, None);
    }
    Ok(d)
}

/// `_is_analytic(f, x)`.
pub(super) fn is_analytic(c: &Context, f: &Expr, x: &Expr) -> bool {
    !super::super::has_node(f, |e| {
        matches!(e.node(), Node::Func(Func::Heaviside | Func::Abs, _))
            && c.free_symbols(e).contains(x)
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerMellinContextInternal {
    /// `my_imt(F, s, x, strip)`.
    fn mellin_my_imt(&self, f: &Expr, s: &Expr, x: &Expr, strip: &(Expr, Expr)) -> TResult<Expr>;
    /// The forward and inverse transform of `f` (`None` for an
    /// `IntegralTransformError`).
    fn mellin_round_trip(&self, f: &Expr, x: &Expr, s: &Expr) -> TResult<Option<Expr>>;
    /// The recursive tail of `_rewrite_single(f, x, recursive=True)`.
    fn meijer_recursive_mellin(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite>>;
}

impl MeijerMellinContextInternal for crate::Context {
    fn mellin_my_imt(&self, f: &Expr, s: &Expr, x: &Expr, strip: &(Expr, Expr)) -> TResult<Expr> {
        match self.mellin_inverse(f, s, x, strip) {
            Err(TErr::Strip) => {
                let g = self.simplify(&self.cancel(&self.expand(f)?, &[])?, Default::default())?;
                self.mellin_inverse(&g, s, x, strip).map_err(|e| match e {
                    // The callers go on with other methods.
                    TErr::Strip => TErr::Err(Error::NotImplemented(
                        "Gammas partially over the strip.".into(),
                    )),
                    e => e,
                })
            }
            r => r,
        }
    }
    fn mellin_round_trip(&self, f: &Expr, x: &Expr, s: &Expr) -> TResult<Option<Expr>> {
        let (big_f, strip, _) = match self.mellin_forward(f, x, s) {
            Ok(r) => r,
            Err(TErr::Transform(..)) => return Ok(None),
            Err(e) => return Err(e),
        };
        match self.mellin_my_imt(&big_f, s, x, &strip) {
            Ok(g) => Ok(Some(g)),
            Err(TErr::Transform(..)) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn meijer_recursive_mellin(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite>> {
        let s = dummy(self, "s", "rewrite-single", f, &[])?;
        let mut g = self.mellin_round_trip(f, x, &s)?;
        if g.is_none() {
            let a = dummy_(self, "a", "rewrite-single", &[])?;
            if !self.free_symbols(f).contains(&a) && is_analytic(self, f, x) {
                let fa = self.subs(f, x, &self.mul_(vec![a.clone(), x.clone()]))?;
                g = match self.mellin_round_trip(&fa, x, &s)? {
                    Some(g) => Some(self.subs(&g, &a, &self.one())?),
                    None => None,
                };
            }
        }
        let Some(g) = g else {
            return Ok(None);
        };
        if super::super::has_node(&g, |e| {
            matches!(
                e.node(),
                Node::Special(Special::Infinity | Special::NaN | Special::ComplexInfinity)
            )
        }) {
            return Ok(None);
        }
        let mut terms = vec![];
        for t in self.make_add_args(&g) {
            let (c, m) = self.as_independent(&t, std::slice::from_ref(x), Some(false));
            let m = self.make_mul_args(&m);
            if m.len() > 1 {
                return Err(Error::NotImplemented("Unexpected form...".into()));
            }
            let Some(m) = m.first().filter(|m| has(m, x)) else {
                return Err(Error::Index("tuple index out of range".into()));
            };
            let Some(mut gg) = G::from_expr(m) else {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'argument'",
                    crate::order::class_name(m)
                )));
            };
            let (a, b) = get_coeff_exp(self, &gg.argument, x)?;
            let a = super::rewrite::polar_coefficient(self, &a)?;
            gg.argument = self.mul_(vec![a, self.pow_(x, &b)]);
            terms.push(Term {
                coefficient: c,
                exponent: self.zero(),
                g: gg,
                coefficient_is_literal: false,
                exponent_is_literal: true,
            });
        }
        Ok(Some(Rewrite {
            terms,
            condition: truth(self),
            condition_is_literal: true,
        }))
    }
}
