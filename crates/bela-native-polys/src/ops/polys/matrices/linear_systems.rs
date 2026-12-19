//! Ring-linear systems and coefficient matrices over owned native values.
use super::{distributed::seq, domainmatrix::dm_err, domains::dom};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Args, Ctx, NativeError, Op, Result, Value,
    op::{Lit, Ty, opt, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    matrices::Rep,
    rings::{PolyRing, SPoly},
    solvers::{self, LinSol, LinSysError},
};
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn ring(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<PolyRing>> {
    if let Some(Dom::Poly(r)) = ctx.domain(v)? {
        return Ok(r);
    }
    ctx.poly_ring(v)?
        .map(|(r, _)| r)
        .ok_or_else(|| Error::Type("expected a polynomial ring".into()).into())
}
fn element(p: SPoly) -> Value {
    Value::element(&Dom::Poly(p.ring.clone()), Coef::Poly(Arc::new(p)))
}
fn solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw = a.truthy(ctx, 2)?;
    let r = ring(ctx, &a.value(1))?;
    if !r.dom.is_field() {
        return Err(Error::Assertion(String::new()).into());
    }
    let mut eqs = Vec::new();
    for v in seq(ctx, &a.value(0))? {
        if let Some((_, Coef::Poly(p))) = crate::elements::element_of(ctx, &v)? {
            eqs.push((*p).clone());
            continue;
        }
        let pairs = if let Value::Dict(items) = v {
            items
        } else {
            seq(ctx, &v)?
                .iter()
                .map(|entry| {
                    let pair = seq(ctx, entry)?;
                    if pair.len() != 2 {
                        return Err(Error::InvalidArgument(
                            "dictionary update sequence element has length other than 2".into(),
                        )
                        .into());
                    }
                    Ok((pair[0].clone(), pair[1].clone()))
                })
                .collect::<Result<Vec<_>>>()?
        };
        let terms = pairs
            .iter()
            .map(|(m, c)| {
                Ok((
                    super::distributed::monom(ctx, m)?,
                    crate::elements::convert(ctx, c, &r.dom)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        eqs.push(SPoly::from_terms(&r, terms));
    }
    let solution = match solvers::solve_lin_sys(&eqs, &r) {
        Ok(Some(solution)) => solution,
        Ok(None) => return Ok(Value::None),
        Err(LinSysError::Nonlinear) => {
            return Err(Error::Polynomial(
                "PolyNonlinearError: Nonlinear term encountered in solve_lin_sys".into(),
            )
            .into());
        }
        Err(LinSysError::Matrix(e)) => return Err(dm_err(e)),
    };
    Ok(Value::Dict(
        solution
            .into_iter()
            .map(|(i, v)| {
                let generator = SPoly::generator(&r, i);
                let (value, expr) = match v {
                    LinSol::Ground(c) => (Value::element(&r.dom, c.clone()), SPoly::ground(&r, c)),
                    LinSol::Poly(p) => (element(p.clone()), p),
                };
                if raw {
                    Ok((element(generator), value))
                } else {
                    let d = Dom::Poly(r.clone());
                    let unit = ctx.core.domain_to_sympy(&r.dom.one(), &r.dom);
                    let mut value = ctx.core.domain_to_sympy(&Coef::Poly(Arc::new(expr)), &d);
                    if unit != ctx.core.one() {
                        value = ctx.core.div(&value, &unit)?;
                    }
                    Ok((
                        Value::Expr(ctx.core.gen_expr(&r.symbols[i])),
                        Value::Expr(value),
                    ))
                }
            })
            .collect::<Result<Vec<_>>>()?,
    ))
}
fn comparable(ctx: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Value::Foreign(_) = value {
        if let Some(expr) = ctx.host.basic_expr(value)? {
            return Ok(Value::Expr(expr));
        }
        if let Some((domain, coef)) = crate::elements::element_of(ctx, value)? {
            return Ok(Value::element(&domain, coef));
        }
    }
    Ok(value.clone())
}
fn matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let coeffs = a.value(0);
    let nrows = ctx.host.sequence_len(&coeffs)?;
    let gens = seq(ctx, &a.value(2))?
        .iter()
        .map(|v| comparable(ctx, v))
        .collect::<Result<Vec<_>>>()?;
    for g in &gens {
        ctx.host.hash_value(g)?;
    }
    let k = dom(ctx, &a.value(3))?;
    let rhs = seq(ctx, &a.value(1))?;
    let mut eqs = Vec::with_capacity(nrows);
    for (eq, rhs) in seq(ctx, &coeffs)?.iter().zip(rhs) {
        let entries = if let Value::Dict(pairs) = eq {
            pairs.clone()
        } else {
            match ctx.host.items(eq)? {
                Some(crate::context::Items::Mapping(entries)) => entries,
                _ => {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'items'",
                        ctx.host.type_name(eq)
                    ))
                    .into());
                }
            }
        };
        let mut row = Vec::new();
        for (g, c) in entries {
            let normalized = comparable(ctx, &g)?;
            let mut index = None;
            for (i, known) in gens.iter().enumerate() {
                let equal = match (&normalized, known) {
                    (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
                        if crate::models::transport::ELEM
                            .borrow(&__n16_payload_0)
                            .is_some()
                            && crate::models::transport::ELEM
                                .borrow(&__n16_payload_1)
                                .is_some() =>
                    {
                        let a = crate::models::transport::ELEM
                            .borrow(&__n16_payload_0)
                            .expect("checked descriptor");
                        let b = crate::models::transport::ELEM
                            .borrow(&__n16_payload_1)
                            .expect("checked descriptor");
                        a.dom == b.dom && a.coef == b.coef
                    }
                    _ => crate::context::native_eq(&normalized, known),
                };
                if equal {
                    index = Some(i);
                }
            }
            let index = index.ok_or_else(|| NativeError::Key {
                message: g.py_repr().unwrap_or_default(),
                key: g.clone(),
            })?;
            row.push((index, crate::elements::convert(ctx, &c, &k)?));
        }
        eqs.push((row, crate::elements::convert(ctx, &rhs, &k)?));
    }
    eqs.resize_with(nrows, || (Vec::new(), k.zero()));
    let m = solvers::eqs_to_matrix(&eqs, gens.len(), &k);
    Ok(Value::DomainMatrix(Arc::new(Rep::Dense(m))))
}
fn infer(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = &super::rings::SRING;
    let positional = vec![a.value(0), a.value(1)];
    let options = vec![
        ("field", Value::Bool(true)),
        ("extension", Value::Bool(true)),
    ];
    let bound = crate::bind(op, positional.clone(), options)?;
    let result = match op.run(ctx, &bound) {
        Ok(v) => v,
        Err(e) if crate::exception_class(&e) == Some("NotInvertible") => {
            let ex = bela_polytools::bridge::ex_domain(ctx.core);
            let bound = crate::bind(op, positional, vec![("domain", Value::Domain(ex))])?;
            op.run(ctx, &bound)?
        }
        Err(e) => return Err(e),
    };
    let Value::Tuple(mut pair) = result else {
        unreachable!("sring returns a pair")
    };
    let elements = pair.pop().expect("elements");
    let (r, _) = ctx
        .poly_ring(&pair.pop().expect("ring"))?
        .expect("sring ring");
    Ok(Value::Tuple(vec![elements, Value::Domain(Dom::Poly(r))]))
}
pub static SOLVE_LIN_SYS: Op = Op::function(
    "solve_lin_sys",
    "sympy.polys.solvers.solve_lin_sys",
    &[
        pos("eqs", Ty::Any),
        pos("ring", Ty::Any),
        opt("_raw", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    solve,
);
pub static EQS_TO_MATRIX: Op = Op::function(
    "eqs_to_matrix",
    "sympy.polys.solvers.eqs_to_matrix",
    &[
        pos("eqs_coeffs", Ty::Any),
        pos("eqs_rhs", Ty::Any),
        pos("gens", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    matrix,
);
pub static SYMPY_EQS_TO_RING: Op = Op::function(
    "sympy_eqs_to_ring",
    "sympy.polys.solvers.sympy_eqs_to_ring",
    &[pos("eqs", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    infer,
);
