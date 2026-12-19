//! The `groebner_basis` constructor.
use std::sync::Arc;

use bela_core::{Error, Expr};
use bela_polys::domain::Dom;
use bela_polytools::groebner::{GroebnerContext, groebner_method};
use bela_polytools::prelude::*;

use super::super::arithmetic::{operand, union};
use super::super::construct::listed;
use super::super::ring::Floor;
use super::super::view::{not_polynomial, obstacle};
use super::{Basis, order};
use crate::op::{Op, Ty, kwonly_required, pos, varargs};
use crate::{Args, Ctx, Items, Result, Value};

pub static GROEBNER_BASIS: Op = Op::function(
    "native.groebner_basis",
    "sympy_bela.groebner_basis",
    &[
        pos("polys", Ty::Any),
        varargs("variables", Ty::Any),
        kwonly_required("monomial_order", Ty::Any),
    ],
    Ty::Any,
    groebner_basis,
)
.conventions(&[&order::MONOMIAL_ORDER])
.missing_argument_hint(
    "pass monomial_order='lex', 'grlex' or 'grevlex': systems disagree on the default and \
     the bases differ",
);

/// The generators: polynomials or expressions, with the variables and floor
/// of each polynomial view.
struct Generators {
    expressions: Vec<Expr>,
    variables: Arc<[Expr]>,
    floor: Floor,
}

fn generators(c: &Ctx<'_>, polys: &Value, given: &[Value]) -> Result<Generators> {
    let items = match c.items(polys)? {
        Some(Items::Sequence(xs)) => xs,
        _ => {
            return Err(Error::Type(
                "groebner_basis needs a list of polynomials, as in groebner_basis([p, q], x, y, \
                 monomial_order='lex')"
                    .into(),
            )
            .into());
        }
    };
    let mut expressions = Vec::with_capacity(items.len());
    let mut from_views: Arc<[Expr]> = Arc::from([]);
    let mut floor = Floor::Integers;
    for item in &items {
        let x = operand(c, item)?
            .ok_or_else(|| Error::Type("groebner_basis needs polynomials or expressions".into()))?;
        if let Some((vars, f)) = &x.view {
            from_views = union(&from_views, vars);
            floor = floor.join(*f);
        }
        expressions.push(x.expression);
    }
    let variables: Arc<[Expr]> = if given.is_empty() {
        // The variables' priority decides the basis, so it is never guessed:
        // only a single variable may stay implicit.
        let mut all = from_views.to_vec();
        for e in &expressions {
            for s in c.core.free_symbols_sorted(e) {
                if !all.contains(&s) {
                    all.push(s);
                }
            }
        }
        if all.len() != 1 {
            return Err(Error::InvalidArgument(
                "list the variables in priority order, as in groebner_basis([p, q], x, y, \
                 monomial_order='lex'); with several, their order changes the basis"
                    .into(),
            )
            .into());
        }
        all.into()
    } else {
        listed(c, given)?.into()
    };
    for e in &expressions {
        if let Some(why) = obstacle(e, &variables) {
            return Err(not_polynomial(c, e, &variables, &why));
        }
    }
    Ok(Generators {
        expressions,
        variables,
        floor,
    })
}

/// Engine polynomials of `expressions` over one common, exact ring.
pub(super) fn common_polys(
    c: &Ctx<'_>,
    expressions: &[Expr],
    variables: &[Expr],
) -> Result<Vec<bela_polytools::poly::Poly>> {
    let polys = c
        .core
        .parallel_polys(expressions, variables)?
        .ok_or_else(|| Error::InvalidArgument("groebner_basis needs polynomials".into()))?;
    if let Some(p) = polys.first()
        && !p.dom.is_exact()
    {
        return Err(Error::InvalidArgument(
            "Gröbner bases need exact coefficients; floating-point coefficients would make \
             the basis unreliable (convert them to rationals first)"
                .into(),
        )
        .into());
    }
    Ok(polys)
}

fn groebner_basis(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let order = order::parse(c, a, 2)?;
    let g = generators(c, &a.value(0), &a.varargs)?;
    let polys = if g.expressions.is_empty() {
        vec![]
    } else {
        common_polys(c, &g.expressions, &g.variables)?
    };
    let method = groebner_method(None).map_err(bela_core::Error::from)?;
    let basis = c
        .core
        .groebner_basis_of(&polys, g.variables.to_vec(), order, method)
        .map_err(bela_core::Error::from)?;
    let polynomials = basis.basis.iter().map(|p| c.core.poly_as_expr(p)).collect();
    let floor = match basis.dom {
        Dom::QQ => g.floor.join(Floor::Rationals),
        _ => g.floor,
    };
    Ok(Basis {
        basis,
        polynomials,
        variables: g.variables,
        floor,
    }
    .value())
}
