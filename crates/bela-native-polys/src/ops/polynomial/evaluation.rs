//! Putting something in for the variables: calling (`P(2)`, the value, an
//! `Expression`), `P.then(Q)` (Q(P(x)), read left to right: P first, then
//! Q; a `Polynomial`) and `P.substitute({x: 2})` (some variables; the variables
//! stay).
use bela_core::hash::ExprMap;
use bela_core::{Compound, Error, Expr, Node};
use bela_polys::domain::Dom;
use bela_polytools::prelude::*;

use super::view::{self, Polynomial};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Items, Result, Value};

/// A `TypeError` unless `given` values were passed, one per variable.
fn arity(p: &Polynomial, given: usize, what: &str) -> Result<()> {
    let n = p.variables.len();
    if given == n {
        return Ok(());
    }
    Err(Error::Type(format!(
        "this polynomial takes {n} {what}{} (one per variable, in order), not {given}",
        if n == 1 { "" } else { "s" },
    ))
    .into())
}

fn replace(c: &Ctx<'_>, e: &Expr, variables: &[Expr], values: Vec<Expr>) -> Expr {
    let map: ExprMap<Expr> = variables.iter().cloned().zip(values).collect();
    c.core.xreplace_one(e, &map)
}

pub static CALL: Op = Op::method(
    "Polynomial.__call__",
    "sympy_bela.Polynomial.__call__",
    "Polynomial",
    &[pos("self", Ty::Any), varargs("values", Ty::Any)],
    Ty::Any,
    call,
);

fn call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = view::this(a)?;
    arity(this, a.varargs.len(), "value")?;
    let mut values = Vec::with_capacity(a.varargs.len());
    for v in &a.varargs {
        values.push(view::expression_of(c, v)?.map_or_else(|| c.convert(v), Ok)?);
    }
    if let [r] = values.as_slice()
        && matches!(r.node(), Node::Compound(Compound::CRootOf, _))
        && let Some(value) = at_root(c, this, r)?
    {
        return Ok(Value::Expr(value));
    }
    Ok(Value::Expr(replace(
        c,
        &this.expression,
        &this.variables,
        values,
    )))
}

/// P(r) for an exact root r of an irreducible m: (P rem m)(r), which is 0
/// when m divides P. `None` when P does not have rational coefficients.
fn at_root(c: &Ctx<'_>, this: &Polynomial, r: &Expr) -> Result<Option<Expr>> {
    let cx = c.core;
    let (m, _) = cx.rootof_parts(r)?;
    let x = &this.variables[0];
    let generator: ExprMap<Expr> = [(m.gens[0].clone(), x.clone())].into_iter().collect();
    let m = cx.xreplace_one(&cx.poly_as_expr(&m), &generator);
    let Some(polys) = cx.parallel_polys(&[this.expression.clone(), m], std::slice::from_ref(x))?
    else {
        return Ok(None);
    };
    if !matches!(polys[0].dom, Dom::ZZ | Dom::QQ) {
        return Ok(None);
    }
    let (_, rem) = cx.poly_div(&polys[0], &polys[1])?;
    Ok(Some(replace(
        c,
        &cx.poly_as_expr(&rem),
        std::slice::from_ref(x),
        vec![r.clone()],
    )))
}

pub static THEN: Op = Op::method(
    "Polynomial.then",
    "sympy_bela.Polynomial.then",
    "Polynomial",
    &[pos("self", Ty::Any), pos("polynomial", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = view::this(a)?;
        let value = a.value(1);
        let Some(q) = view::get(&value) else {
            return Err(
                Error::Type("then() takes a Polynomial: P.then(Q) is Q(P(x))".into()).into(),
            );
        };
        let [variable] = q.variables.as_ref() else {
            return Err(Error::Type(format!(
                "then() puts this polynomial into a polynomial in one variable, \
                 not {}; use substitute() to replace several variables",
                q.variables.len()
            ))
            .into());
        };
        // Q(P): P goes in for Q's variable; the result is in P's variables.
        let e = replace(
            c,
            &q.expression,
            std::slice::from_ref(variable),
            vec![this.expression.clone()],
        );
        view::make(c.core, e, this.variables.clone(), this.floor.join(q.floor))
    },
);

pub static SUBSTITUTE: Op = Op::method(
    "Polynomial.substitute",
    "sympy_bela.Polynomial.substitute",
    "Polynomial",
    &[pos("self", Ty::Any), pos("mapping", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = view::this(a)?;
        let Some(Items::Mapping(items)) = c.items(&a.value(1))? else {
            return Err(Error::Type(
                "substitute() takes a dict of values, as in P.substitute({x: 2})".into(),
            )
            .into());
        };
        let mut map = ExprMap::default();
        for (k, v) in &items {
            let k = c.convert(k)?;
            if !matches!(k.node(), Node::Symbol(_)) {
                return Err(Error::Type(format!(
                    "substitute() replaces symbols, not {}",
                    bela_core::display::to_str(&k)
                ))
                .into());
            }
            let v = view::expression_of(c, v)?.map_or_else(|| c.convert(v), Ok)?;
            map.insert(k, v);
        }
        let e = c.core.xreplace_one(&this.expression, &map);
        this.same_variables(c.core, e, this.floor)
    },
);
