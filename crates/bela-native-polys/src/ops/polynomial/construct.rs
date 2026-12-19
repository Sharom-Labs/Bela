//! `Polynomial(expr, *variables, coefficient_ring=None)` and its metadata.
use bela_core::{Error, Expr, Node};
use bela_polytools::prelude::*;

use super::ring::{self, Floor};
use super::view::{self, Polynomial, obstacle};
use crate::op::{Lit, Op, Ty, kwonly, pos, varargs};
use crate::{Args, Ctx, Result, Value};

pub static NEW: Op = Op::function(
    "native.Polynomial",
    "sympy_bela.Polynomial",
    &[
        pos("expr", Ty::Any),
        varargs("variables", Ty::Any),
        kwonly("coefficient_ring", Ty::Any, Lit::None),
    ],
    Ty::Any,
    new,
);

fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let source = a.value(0);
    let expression = view::expression_of(c, &source)?.map_or_else(|| c.convert(&source), Ok)?;
    let variables = variables(c, &source, &expression, &a.varargs)?;
    for variable in &variables {
        if let Node::Symbol(symbol) = variable.node() {
            let declared = match symbol.declared_domain() {
                Some(domain) => *domain != c.core.set_singleton(bela_core::Compound::Complexes),
                None => {
                    symbol
                        .given()
                        .iter()
                        .any(|(fact, _)| *fact != bela_core::assume::Fact::Commutative)
                        || !symbol.custom_assumptions().is_empty()
                }
            };
            if declared {
                return Err(Error::InvalidArgument(format!(
                    "polynomial variable {} must be an undeclared symbol; use a declared symbol as a coefficient",
                    symbol.name()
                ))
                .into());
            }
        }
    }
    if let Some(why) = obstacle(&expression, &variables) {
        return Err(view::not_polynomial(c, &expression, &variables, &why));
    }
    let inherited = view::get(&source).map_or(Floor::Integers, |p| p.floor);
    let floor = match ring::declared(c, &a.value(2))? {
        Some(floor) => {
            let p = c.core.poly_new(&expression, &variables, None)?;
            ring::check_declared(c.core, &p, floor)?;
            floor
        }
        None => inherited,
    };
    Ok(Polynomial {
        expression: c.core.expand(&expression)?,
        variables: variables.into(),
        floor,
    }
    .value())
}

fn variables(c: &Ctx<'_>, source: &Value, e: &Expr, given: &[Value]) -> Result<Vec<Expr>> {
    if given.is_empty() {
        if let Some(p) = view::get(source) {
            return Ok(p.variables.to_vec());
        }
        // One free symbol is the variable; with several, their order decides
        // calls and leading terms, so the caller lists them.
        let found = c.core.free_symbols_sorted(e);
        let shown = bela_core::display::to_str(e);
        return match found.len() {
            1 => Ok(found),
            0 => Err(Error::InvalidArgument(format!(
                "{shown} has no variables; list them, as in Polynomial(5, x)"
            ))
            .into()),
            _ => {
                let names = found
                    .iter()
                    .map(bela_core::display::to_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(Error::InvalidArgument(format!(
                    "{shown} has several free symbols ({names}); list the variables in \
                     order, as in Polynomial(expr, {names})"
                ))
                .into())
            }
        };
    }
    listed(c, given)
}

/// Variables listed by the caller: distinct symbols, in order.
pub(super) fn listed(c: &Ctx<'_>, given: &[Value]) -> Result<Vec<Expr>> {
    let mut out: Vec<Expr> = Vec::with_capacity(given.len());
    for v in given {
        let x = c.convert(v)?;
        if !matches!(x.node(), Node::Symbol(_)) {
            return Err(Error::Type(format!(
                "polynomial variables must be symbols, not {}",
                bela_core::display::to_str(&x)
            ))
            .into());
        }
        if out.contains(&x) {
            return Err(Error::InvalidArgument(format!(
                "variable {} is listed twice",
                bela_core::display::to_str(&x)
            ))
            .into());
        }
        out.push(x);
    }
    Ok(out)
}

pub static VARIABLES: Op = Op::method(
    "Polynomial.variables",
    "sympy_bela.Polynomial.variables",
    "Polynomial",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_, a| {
        let p = view::this(a)?.variables.clone();
        Ok(Value::Tuple(p.iter().cloned().map(Value::Expr).collect()))
    },
);

pub static COEFFICIENT_RING: Op = Op::method(
    "Polynomial.coefficient_ring",
    "sympy_bela.Polynomial.coefficient_ring",
    "Polynomial",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let p = view::this(a)?;
        let poly = p.poly(c.core)?;
        match ring::named(&poly) {
            Some(floor) => Ok(Value::Expr(ring::set(c.core, floor))),
            None => Err(Error::NotImplemented(format!(
                "the coefficient ring of {} ({:?}) has no native name yet",
                bela_core::display::to_str(&p.expression),
                poly.dom
            ))
            .into()),
        }
    },
);
