//! Other forms of the same polynomial: `horner_form()` (nested
//! multiplication, by the listed variables in order; an `Expression`, since
//! a `Polynomial` is always expanded) and
//! `functional_decomposition()` (P = f₁(f₂(…fₙ))).
use bela_polytools::options::PolyOpts;
use bela_polytools::prelude::*;

use bela_polytools::poly::Poly;

use super::view;
use crate::op::Op;
use crate::{Ctx, Result, Value};

pub static HORNER_FORM: Op = super::method!(
    "Polynomial.horner_form",
    "sympy_bela.Polynomial.horner_form",
    |c, a| {
        let p = view::this(a)?;
        let form = c
            .core
            .horner(&p.expression, &PolyOpts::with_gens(&p.variables))?;
        Ok(Value::Expr(form))
    },
);

pub static FUNCTIONAL_DECOMPOSITION: Op = super::method!(
    "Polynomial.functional_decomposition",
    "sympy_bela.Polynomial.functional_decomposition",
    |c, a| {
        let p = view::this(a)?;
        p.univariate("functional_decomposition()")?;
        let poly = p.poly(c.core)?;
        // Over the field: over the integers a decomposition can need
        // fractions inside (4x⁴ + 4x³ + x² = 4(x² + x/2)²), and the ring
        // algorithm would miss it.
        let parts = c.core.poly_decompose(&c.core.poly_to_field(&poly)?)?;
        if parts.len() < 2 {
            return Ok(Value::List(vec![a.value(0)]));
        }
        let parts = integral(c, parts)?;
        Ok(Value::List(
            parts
                .iter()
                .map(|f| p.same_variables(c.core, c.core.poly_as_expr(f), p.floor))
                .collect::<Result<_>>()?,
        ))
    },
);

/// Rescale each inner component to a primitive integer polynomial with a
/// positive leading coefficient, compensating in the next one out, so that
/// the composition is unchanged.
fn integral(c: &Ctx<'_>, mut parts: Vec<Poly>) -> Result<Vec<Poly>> {
    let cx = c.core;
    for i in (1..parts.len()).rev() {
        let g = &parts[i];
        let (_, cleared) = cx.poly_clear_denoms(g, true)?;
        let (_, mut primitive) = cx.poly_primitive(&cleared)?;
        if cx
            .poly_lc(&primitive)
            .as_number()
            .is_some_and(|n| n.is_negative())
        {
            primitive = cx.poly_neg(&primitive);
        }
        // primitive = λ·g, so f(g) = f(y/λ) at y = primitive.
        let lambda = cx.div(&cx.poly_lc(&primitive), &cx.poly_lc(g))?;
        let x = &g.gens[0];
        let inverse = cx.poly_new_dom(&cx.div(x, &lambda)?, std::slice::from_ref(x), &g.dom)?;
        parts[i - 1] = cx.poly_compose(&parts[i - 1], &inverse)?;
        parts[i] = primitive;
    }
    Ok(parts)
}
