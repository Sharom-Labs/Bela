//! Primitive-element computation over existing expression and polynomial values.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, kwonly, opt, pos};
use crate::{Ctx, Op, Result, Ty, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::{Expr, Node};
use bela_polys::domain::{Coef, Dom};
use bela_polytools::prelude::NumberfieldsContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn extension(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let e = ctx.strict_sympify(v)?;
    if let Node::Opaque(class, args) = e.node()
        && class.name() == "AlgebraicNumber"
        && args.len() >= 2
        && let Node::Compound(bela_core::Compound::Tuple, cs) = args[1].node()
    {
        let mut value = ctx.core.zero();
        for c in cs {
            value = ctx
                .core
                .add([ctx.core.mul([value, args[0].clone()])?, c.clone()])?;
        }
        return Ok(value);
    }
    Ok(e)
}
pub static PRIMITIVE_ELEMENT: Op = Op::function(
    "primitive_element",
    "sympy.polys.numberfields.subfield.primitive_element",
    &[
        pos("extension", Ty::Any),
        opt("x", Ty::Any, Lit::None),
        kwonly("ex", Ty::Truthy, Lit::Bool(false)),
        kwonly("polys", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let v = a.value(0);
        if !ctx.truthy(&v)? {
            return Err(bela_core::Error::InvalidArgument(
                "Cannot compute primitive element for empty extension".into(),
            )
            .into());
        }
        let values = match &v {
            Value::Str(s) => s.chars().map(|c| Value::str(&c.to_string())).collect(),
            _ => super::distributed::seq(ctx, &v)?,
        };
        if values.is_empty() {
            return Err(bela_core::Error::Index("list index out of range".into()).into());
        }
        let exts = values
            .iter()
            .map(|v| extension(ctx, v))
            .collect::<Result<Vec<_>>>()?;
        let ex = a.truthy(ctx, 2)?;
        let core = ctx.core;
        let (f, coeffs, reps) = if ex {
            let (f, c, r) = core.nf_primitive_element_ex(&exts)?;
            (f, c, Some(r))
        } else {
            let (f, c) = core.nf_primitive_element(&exts)?;
            (f, c, None)
        };
        let pure = a.value(1).is_none();
        let x = if pure {
            Value::Expr(core.dummy(Some("x"), &[], None)?)
        } else {
            a.value(1)
        };
        let opt = super::options::Options::build(
            ctx,
            std::slice::from_ref(&x),
            &[("domain".into(), Value::Domain(Dom::QQ))],
        )?;
        let gens = opt.poly_opts().gens;
        let poly = if gens.len() == 1 {
            Value::poly(
                bela_polytools::poly::Poly {
                    rep: bela_polys::densebasic::Dmp::L(
                        f.iter().cloned().map(Coef::Rat).collect(),
                    ),
                    gens,
                    dom: Dom::QQ,
                },
                pure && (!ex || coeffs.iter().all(|c| *c == 0)),
            )
        } else {
            let op = &super::poly_new::POLY_NEW;
            let args = crate::bind(
                op,
                vec![
                    Value::Str(
                        if pure && (!ex || coeffs.iter().all(|c| *c == 0)) {
                            "PurePoly"
                        } else {
                            "Poly"
                        }
                        .into(),
                    ),
                    Value::List(
                        f.into_iter()
                            .map(|q| Value::element(&Dom::QQ, Coef::Rat(q)))
                            .collect(),
                    ),
                    x,
                ],
                vec![("domain", Value::Domain(Dom::QQ))],
            )?;
            op.run(ctx, &args)?
        };
        let result = if a.truthy(ctx, 3)? {
            poly
        } else {
            let __n16_source_115 = poly;
            let Some(p) = crate::models::transport::poly(&__n16_source_115) else {
                unreachable!()
            };
            Value::Expr(core.poly_as_expr(&p.poly))
        };
        let mut out = vec![
            result,
            Value::List(coeffs.into_iter().map(Value::int).collect()),
        ];
        if let Some(reps) = reps {
            out.push(Value::List(
                reps.into_iter()
                    .map(|r| {
                        Value::List(
                            r.into_iter()
                                .map(|q| Value::element(&Dom::QQ, Coef::Rat(q)))
                                .collect(),
                        )
                    })
                    .collect(),
            ));
        }
        Ok(Value::Tuple(out))
    },
);
