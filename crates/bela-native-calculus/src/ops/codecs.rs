//! Private codec construction/protocol probes, shared by both adapters.
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use std::sync::Arc;

pub static SLICE_NEW: Op = Op::function(
    "_slice_new",
    "sympy_bela._runtime.slice_new",
    &[
        opt("start", Ty::Any, Lit::None),
        opt("stop", Ty::Any, Lit::None),
        opt("step", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |_, a| {
        Ok(Value::Slice(Arc::new(crate::slice::Slice {
            start: a.value(0),
            stop: a.value(1),
            step: a.value(2),
            original: None,
        })))
    },
)
.borrow_objects();
pub static SLICE_INDICES: Op = Op::function(
    "_slice_indices",
    "sympy_bela._runtime.slice_indices",
    &[pos("value", Ty::Any), pos("length", Ty::Any)],
    Ty::Any,
    slice_indices,
);
fn slice_indices(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Value::Slice(slice) = a.value(0) else {
        return Err(bela_core::Error::Type("expected a slice".into()).into());
    };
    let length = ctx.host.index_integer(&a.value(1))?.to_big();
    let (start, stop, step) = slice.indices(ctx, &length)?;
    Ok(Value::Tuple(vec![
        Value::Int(start.into()),
        Value::Int(stop.into()),
        Value::Int(step.into()),
    ]))
}

pub static OBJECT_NEW: Op = Op::function(
    "_object_new",
    "sympy_bela._runtime.object_new",
    &[
        pos("class_name", Ty::Any),
        pos("names", Ty::Any),
        pos("values", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let class = ctx.host.to_str(&a.value(0))?;
        if !matches!(
            class.as_str(),
            "types.SimpleNamespace"
                | "lark.Token"
                | "lark.Tree"
                | "lark.tree.Meta"
                | "sympy.simplify.hyperexpand.Hyper_Function"
                | "sympy.simplify.hyperexpand.G_Function"
                | "sympy.core.exprtools.Factors"
                | "sympy.codegen.rewriting.FuncMinusOneOptim"
                | "sympy.ntheory.elliptic_curve.EllipticCurve"
                | "sympy.ntheory.elliptic_curve.EllipticCurvePoint"
                | "sympy.plotting.intervalmath.interval_arithmetic.interval"
        ) {
            return Err(bela_core::Error::Type(format!(
                "unsupported runtime object class '{class}'"
            ))
            .into());
        }
        let names = crate::context::readers::list(ctx, &a.value(1))?;
        let values = crate::context::readers::list(ctx, &a.value(2))?;
        if names.len() != values.len() {
            return Err(bela_core::Error::InvalidArgument(
                "field names and values differ in length".into(),
            )
            .into());
        }
        let fields = names
            .iter()
            .zip(values)
            // A plain namespace stores container objects, including their
            // mutable identities. Specialized legacy records below retain
            // their existing serialized-field codecs.
            .map(|(n, v)| {
                let value = if class == "types.SimpleNamespace" {
                    crate::object::copy::adopt_snapshot(ctx, v)?
                } else {
                    v
                };
                Ok((ctx.host.to_str(n)?, value))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut object = crate::runtime_object::RuntimeObject {
            class,
            fields,
            text: None,
            original: None,
        };
        let required: &[&str] = match object.class.as_str() {
            "lark.Token" => &["type", "value"],
            "lark.Tree" => &["data", "children"],
            "sympy.simplify.hyperexpand.Hyper_Function" => &["ap", "bq"],
            "sympy.simplify.hyperexpand.G_Function" => &["an", "ap", "bm", "bq"],
            "sympy.core.exprtools.Factors" => &["factors"],
            "sympy.ntheory.elliptic_curve.EllipticCurve" => {
                &["a1", "a2", "a3", "a4", "a6", "modulus"]
            }
            "sympy.ntheory.elliptic_curve.EllipticCurvePoint" => &["x", "y", "z", "curve"],
            "sympy.plotting.intervalmath.interval_arithmetic.interval" => {
                &["start", "end", "is_valid"]
            }
            _ => &[],
        };
        for required in required {
            object.attribute(required)?;
        }
        if object.class == "lark.Token" {
            object.text = Some(ctx.host.to_str(&object.attribute("value")?)?);
        }
        Ok(Value::RuntimeObject(Arc::new(object)))
    },
);
pub static OBJECT_SNAPSHOT: Op = Op::function(
    "_object_snapshot",
    "sympy_bela._runtime.object_snapshot",
    &[pos("value", Ty::Any), pos("class_name", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let class = ctx.host.to_str(&a.value(1))?;
        ctx.host
            .object_snapshot(&a.value(0), &class)?
            .map(Value::RuntimeObject)
            .ok_or_else(|| bela_core::Error::Type(format!("expected {class}")).into())
    },
);
pub static OBJECT_ATTRIBUTE: Op = Op::function(
    "_object_attribute",
    "sympy_bela._runtime.object_attribute",
    &[pos("value", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        ctx.host
            .get_attr(&a.value(0), &ctx.host.to_str(&a.value(1))?)
    },
);

pub static FUNCTION_IDENTITY: Op = Op::function(
    "_function_identity",
    "sympy_bela._runtime.function_identity",
    &[pos("function", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        ctx.host
            .function_reference(&a.value(0))?
            .map(Value::Function)
            .ok_or_else(|| bela_core::Error::Type("expected a function class".into()).into())
    },
);
pub static FUNCTION_SAME: Op = Op::function(
    "_function_same",
    "sympy_bela._runtime.function_same",
    &[pos("left", Ty::Any), pos("right", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = ctx.host.function_reference(&a.value(0))?;
        let g = ctx.host.function_reference(&a.value(1))?;
        Ok(Value::Bool(matches!((f, g), (Some(f), Some(g)) if f == g)))
    },
);
pub static FUNCTION_APPLY: Op = Op::function(
    "_function_apply",
    "sympy_bela._runtime.function_apply",
    &[pos("function", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let Some(function) = ctx.host.function_reference(&a.value(0))? else {
            return Err(bela_core::Error::Type("expected a function class".into()).into());
        };
        let args = crate::context::readers::list(ctx, &a.value(1))?
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(function.apply(ctx.core, &args)?))
    },
);

pub static KNOWN_FUNCTION: Op = Op::function(
    "_known_function",
    "sympy_bela._runtime.known_function",
    &[pos("name", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let name = ctx.host.to_str(&a.value(0))?;
        crate::function_classes::known(&name)
            .map(Value::Function)
            .ok_or_else(|| {
                bela_core::Error::InvalidArgument(format!("no native function class '{name}'"))
                    .into()
            })
    },
);
