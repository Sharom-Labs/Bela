//! Transform construction, hints and result policies shared by both adapters.
use bela_native_matrix_support::MatrixHost as _;
use crate::bind::Args;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Ctx, Items, Value};
use bela_core::{Error, Expr, Func};
#[allow(unused_imports)]
use bela_integrals::prelude::*;
use bela_integrals::transforms::Hints;
use bela_integrals::transforms::Value as TransformValue;
use bela_integrals::transforms::none_sentinel;

pub fn output(v: TransformValue) -> Value {
    let e = Value::Expr;
    match v {
        TransformValue::Plain(f) => e(f),
        TransformValue::Cond(f, c) => Value::Tuple(vec![e(f), e(c)]),
        TransformValue::Strip(f, (a, b), c) => {
            Value::Tuple(vec![e(f), Value::Tuple(vec![e(a), e(b)]), e(c)])
        }
        TransformValue::Plane(f, p, c) => Value::Tuple(vec![e(f), e(p), e(c)]),
    }
}
fn hints(ctx: &Ctx<'_>, a: &Args) -> Result<Hints> {
    let mut hints = Hints::default();
    for (name, value) in &a.varkw {
        let slot = match name.as_str() {
            "simplify" => &mut hints.simplify,
            "noconds" => &mut hints.noconds,
            "needeval" => &mut hints.needeval,
            "as_meijerg" => &mut hints.as_meijerg,
            _ => continue,
        };
        *slot = Some(ctx.truthy(value)?);
    }
    Ok(hints)
}
fn run(ctx: &Ctx<'_>, node: Expr, hints: &Hints) -> Result<Value> {
    bela_integrals::clear_stale_errors();
    Ok(output(
        ctx.detached(|| ctx.core.transform_doit(&node, hints))?,
    ))
}
macro_rules! forward {
    ($id:ident, $name:literal, $func:ident, [$($p:literal),+]) => {
        pub static $id: Op = Op::function($name, concat!("sympy.integrals.transforms.", $name),
            &[$(pos($p, Ty::Any),)+varkw("hints")], Ty::Any, |ctx,a| {
                let mut args=Vec::new();
                for i in 0..a.op.params.len()-1 { args.push(ctx.sympify_expr(&a.value(i))?); }
                let node=ctx.core.func(Func::$func,&args)?;
                run(ctx,node,&hints(ctx,a)?)
            });
    };
}
forward!(
    MELLIN_TRANSFORM,
    "mellin_transform",
    MellinTransform,
    ["f", "x", "s"]
);
forward!(
    FOURIER_TRANSFORM,
    "fourier_transform",
    FourierTransform,
    ["f", "x", "k"]
);
forward!(
    INVERSE_FOURIER_TRANSFORM,
    "inverse_fourier_transform",
    InverseFourierTransform,
    ["F", "k", "x"]
);
forward!(
    SINE_TRANSFORM,
    "sine_transform",
    SineTransform,
    ["f", "x", "k"]
);
forward!(
    INVERSE_SINE_TRANSFORM,
    "inverse_sine_transform",
    InverseSineTransform,
    ["F", "k", "x"]
);
forward!(
    COSINE_TRANSFORM,
    "cosine_transform",
    CosineTransform,
    ["f", "x", "k"]
);
forward!(
    INVERSE_COSINE_TRANSFORM,
    "inverse_cosine_transform",
    InverseCosineTransform,
    ["F", "k", "x"]
);
forward!(
    HANKEL_TRANSFORM,
    "hankel_transform",
    HankelTransform,
    ["f", "r", "k", "nu"]
);
forward!(
    INVERSE_HANKEL_TRANSFORM,
    "inverse_hankel_transform",
    InverseHankelTransform,
    ["F", "k", "r", "nu"]
);

pub static INVERSE_MELLIN_TRANSFORM: Op = Op::function(
    "inverse_mellin_transform",
    "sympy.integrals.transforms.inverse_mellin_transform",
    &[
        pos("F", Ty::Any),
        pos("s", Ty::Any),
        pos("x", Ty::Any),
        pos("strip", Ty::Any),
        varkw("hints"),
    ],
    Ty::Any,
    |ctx, a| {
        let value = a.value(3);
        let strip = if let Value::Str(s) = &value {
            Some(Items::Sequence(
                s.chars()
                    .map(|c| Value::Str(c.to_string().into()))
                    .collect(),
            ))
        } else {
            ctx.items(&value)?
        };
        let mut bounds = Vec::with_capacity(2);
        for i in 0..2 {
            let bound = match &strip {
                Some(Items::Sequence(xs)) => xs.get(i).cloned().ok_or_else(|| {
                    Error::Index(format!(
                        "{} index out of range",
                        match value {
                            Value::List(_) => "list",
                            Value::Str(_) => "string",
                            _ => "tuple",
                        }
                    ))
                })?,
                Some(Items::Mapping(ps)) => {
                    let key = Value::Int((i as i64).into());
                    let mut found = None;
                    for (k, v) in ps {
                        if ctx.host.eq(k, &key)? {
                            found = Some(v.clone());
                            break;
                        }
                    }
                    found.ok_or_else(|| NativeError::Key {
                        key,
                        message: i.to_string(),
                    })?
                }
                _ => {
                    return Err(Error::Type(format!(
                        "'{}' object is not subscriptable",
                        ctx.host.type_name(&value)
                    ))
                    .into());
                }
            };
            bounds.push(bound);
        }
        let mut args = (0..3)
            .map(|i| ctx.sympify_expr(&a.value(i)))
            .collect::<Result<Vec<_>>>()?;
        for bound in bounds {
            args.push(if bound.is_none() {
                none_sentinel(ctx.core, Func::InverseMellinTransform)
            } else {
                ctx.sympify_expr(&bound)?
            });
        }
        let node = ctx.core.func(Func::InverseMellinTransform, &args)?;
        run(ctx, node, &hints(ctx, a)?)
    },
);
macro_rules! doit {
    ($id:ident,$class:literal,$module:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".doit"),
            concat!("sympy.integrals.", $module, ".", $class, ".doit"),
            $class,
            &[pos("self", Ty::Any), varkw("hints")],
            Ty::Any,
            |ctx, a| run(ctx, ctx.sympify_expr(&a.value(0))?, &hints(ctx, a)?),
        );
    };
}
doit!(INTEGRALTRANSFORM_DOIT, "IntegralTransform", "transforms");
doit!(
    HANKELTYPETRANSFORM_DOIT,
    "HankelTypeTransform",
    "transforms"
);
doit!(LAPLACETRANSFORM_DOIT, "LaplaceTransform", "laplace");
doit!(
    INVERSELAPLACETRANSFORM_DOIT,
    "InverseLaplaceTransform",
    "laplace"
);

pub static INVERSE_LAPLACE_TRANSFORM: Op = Op::function(
    "inverse_laplace_transform",
    "sympy.integrals.laplace.inverse_laplace_transform",
    &[
        pos("F", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any),
        opt("plane", Ty::Any, Lit::None),
        varkw("hints"),
    ],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        let s = ctx.sympify_expr(&a.value(1))?;
        let t = ctx.sympify_expr(&a.value(2))?;
        let plane = if a.value(3).is_none() {
            none_sentinel(ctx.core, Func::InverseLaplaceTransform)
        } else {
            ctx.sympify_expr(&a.value(3))?
        };
        let h = hints(ctx, a)?;
        let h = Hints {
            noconds: Some(h.noconds.unwrap_or(true)),
            simplify: Some(h.simplify.unwrap_or(false)),
            ..Hints::default()
        };
        let scalar = |f: Expr| -> Result<TransformValue> {
            let node = ctx.core.func(
                Func::InverseLaplaceTransform,
                &[f, s.clone(), t.clone(), plane.clone()],
            )?;
            bela_integrals::clear_stale_errors();
            Ok(ctx.detached(|| ctx.core.transform_doit(&node, &h))?)
        };
        if crate::matrix_support::is_matrix_base(ctx, &f) {
            let mut m = crate::matrix_support::matrix_of(ctx, &f)?;
            m.data = m
                .data
                .into_iter()
                .map(|e| match scalar(e)? {
                    TransformValue::Plain(e) => Ok(e),
                    TransformValue::Cond(e, c) => Ok(ctx.core.tuple(&[e, c])?),
                    _ => {
                        Err(Error::Type("expected an inverse Laplace transform pair".into()).into())
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            ctx.host.matrix_like(ctx.core, &f, m)
        } else {
            Ok(output(scalar(ctx.sympify_expr(&f)?)?))
        }
    },
);

/// `(F, radius, condition)`, the shape of `laplace_transform`'s result: the
/// series converges where `Abs(z) > radius`. Without a closed form, the sum.
pub static Z_TRANSFORM: Op = Op::function(
    "z_transform",
    "sympy_bela.ext.z_transform",
    &[
        pos("f", Ty::Any),
        pos("n", Ty::Any),
        pos("z", Ty::Any),
        varkw("hints"),
    ],
    Ty::Any,
    |ctx, a| {
        let [f, n, z] = [0, 1, 2].map(|i| ctx.sympify_expr(&a.value(i)));
        let (f, n, z) = (f?, n?, z?);
        let noconds = hints(ctx, a)?.noconds.unwrap_or(false);
        let core = ctx.core;
        let found = ctx.detached(|| {
            bela_integrals::transforms::z_transform::z_transform(core, &f, &n, &z)
        })?;
        Ok(match found {
            Some(t) if noconds => Value::Expr(t.value),
            Some(t) => Value::Tuple(vec![
                Value::Expr(t.value),
                Value::Expr(t.radius),
                Value::Expr(core.special(bela_core::Special::True)),
            ]),
            None => {
                let term = core.mul([f, core.pow(&z, &core.neg(&n)?)?])?;
                let range = core.tuple(&[n, core.zero(), core.special(bela_core::Special::Infinity)])?;
                Value::Expr(core.limits_new(bela_core::expr::Compound::Sum, &term, &[range], 1)?)
            }
        })
    },
);
pub static INVERSE_Z_TRANSFORM: Op = Op::function(
    "inverse_z_transform",
    "sympy_bela.ext.inverse_z_transform",
    &[pos("F", Ty::Any), pos("z", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let [f, z, n] = [0, 1, 2].map(|i| ctx.sympify_expr(&a.value(i)));
        let (f, z, n) = (f?, z?, n?);
        let core = ctx.core;
        Ok(Value::Expr(ctx.detached(|| {
            bela_integrals::transforms::z_transform::inverse_z_transform(core, &f, &z, &n)
        })?))
    },
);

pub static LAPLACE_TRANSFORM: Op = Op::function(
    "laplace_transform",
    "sympy.integrals.laplace.laplace_transform",
    &[
        pos("f", Ty::Any),
        pos("t", Ty::Any),
        pos("s", Ty::Any),
        opt("legacy_matrix", Ty::Any, Lit::Bool(true)),
        varkw("hints"),
    ],
    Ty::Any,
    laplace,
);
fn laplace(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let t = ctx.sympify_expr(&a.value(1))?;
    let s = ctx.sympify_expr(&a.value(2))?;
    let h = hints(ctx, a)?;
    let noconds = h.noconds.unwrap_or(false);
    let inner = Hints {
        noconds: Some(false),
        simplify: Some(h.simplify.unwrap_or(false)),
        ..Hints::default()
    };
    let scalar = |f: Expr| -> Result<TransformValue> {
        let node = ctx
            .core
            .func(Func::LaplaceTransform, &[f, t.clone(), s.clone()])?;
        bela_integrals::clear_stale_errors();
        Ok(ctx.detached(|| ctx.core.transform_doit(&node, &inner))?)
    };
    if !crate::matrix_support::is_matrix_base(ctx, &f) {
        let result = scalar(ctx.sympify_expr(&f)?)?;
        return Ok(if noconds {
            Value::Expr(result.result().clone())
        } else {
            output(result)
        });
    }
    let matrix = crate::matrix_support::matrix_of(ctx, &f)?;
    let legacy = !noconds && a.truthy(ctx, 3)?;
    if legacy {
        ctx.host.deprecation_warning("\nCalling laplace_transform() on a Matrix with noconds=False (the default) is\ndeprecated. Either noconds=True or use legacy_matrix=False to get the new\nbehavior.\n                ","1.9","deprecated-laplace-transform-matrix",2)?;
    }
    let mut data = Vec::new();
    let mut planes = Vec::new();
    let mut conditions = Vec::new();
    for cell in matrix.data {
        let value = scalar(cell)?;
        if noconds {
            data.push(value.result().clone());
            continue;
        }
        let TransformValue::Plane(result, plane, cond) = value else {
            return Err(NativeError::Core(Error::InvalidArgument(
                "expected a Laplace transform triple".into(),
            )));
        };
        if legacy {
            data.push(ctx.core.tuple(&[result, plane, cond])?);
        } else {
            data.push(result);
            planes.push(plane);
            conditions.push(cond);
        }
    }
    let result = ctx.host.matrix_like(
        ctx.core,
        &f,
        bela_core::matrix_data::Matrix::new(matrix.rows, matrix.cols, data),
    )?;
    if legacy || noconds {
        return Ok(result);
    }
    if planes.is_empty() {
        return Err(Error::InvalidArgument(
            "not enough values to unpack (expected 3, got 0)".into(),
        )
        .into());
    }
    let plane = ctx.core.func(Func::Max, &planes)?;
    let cond = ctx.core.and_or(true, conditions)?;
    Ok(Value::Tuple(vec![
        result,
        Value::Expr(plane),
        Value::Expr(cond),
    ]))
}

fn function_head(ctx: &Ctx<'_>, value: &Value) -> Result<bela_core::function::FunctionHead> {
    match ctx.host.function_reference(value)? {
        Some(bela_core::raw::FunctionRef::Head(head)) => Ok(head),
        _ => Err(Error::Type("expected a function class".into()).into()),
    }
}
fn correspondence_pairs(ctx: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    match ctx.items(value)? {
        Some(Items::Mapping(xs)) => Ok(xs),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'items'",
            ctx.host.type_name(value)
        ))
        .into()),
    }
}
pub static LAPLACE_CORRESPONDENCE: Op = Op::function(
    "laplace_correspondence",
    "sympy.integrals.laplace.laplace_correspondence",
    &[
        crate::op::posonly("f", Ty::Any),
        crate::op::posonly("fdict", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        let Some(expr) = ctx.host.basic_expr(&f)? else {
            return Ok(f);
        };
        let pairs = correspondence_pairs(ctx, &a.value(1))?
            .iter()
            .map(|(f, g)| Ok((function_head(ctx, f)?, function_head(ctx, g)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.detached(|| {
            bela_integrals::transforms::laplace_correspondence(ctx.core, &expr, &pairs)
        })?))
    },
)
.borrow_objects();
pub static LAPLACE_INITIAL_CONDS: Op = Op::function(
    "laplace_initial_conds",
    "sympy.integrals.laplace.laplace_initial_conds",
    &[
        crate::op::posonly("f", Ty::Any),
        crate::op::posonly("t", Ty::Any),
        crate::op::posonly("fdict", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let f = ctx.sympify_expr(&a.value(0))?;
        let t = ctx.sympify_expr(&a.value(1))?;
        let pairs = correspondence_pairs(ctx, &a.value(2))?
            .iter()
            .map(|(f, values)| {
                let values = crate::context::expression_args::items(ctx, values)?
                    .iter()
                    .map(|v| ctx.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?;
                Ok((function_head(ctx, f)?, values))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.detached(|| {
            bela_integrals::transforms::laplace_initial_conds(ctx.core, &f, &t, &pairs)
        })?))
    },
);
