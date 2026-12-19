//! Legacy vector method policy over portable values and primitive codecs.
use super::slim_vc1_geometry::ArgumentCodec;
use crate::object::{
    callable::{Function, function},
    iter,
};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Ctx, Result, Value};
use bela_core::{Compound, Error, Expr};
use bela_vector::prelude::*;

/// Callable construction is a binding view: Python keeps its original
/// PyCFunction metadata; native callers get a captured engine callable.
pub enum Output {
    Value(Value),
    Directional(Expr),
    Inverse(Expr),
}
impl Output {
    pub fn native(self) -> Value {
        match self {
            Self::Value(value) => value,
            Self::Inverse(system) => super::slim_vc1_vector_systems::inverse_function(system),
            Self::Directional(direction) => function(Function {
                op: &DIRECTIONAL,
                captures: Value::Tuple(vec![Value::Expr(direction)]),
                capture_names: &["direction"],
                defaults: vec![],
                name: "directional_derivative",
                qualname: "directional_derivative",
                module: "sympy_bela._sympy_bela",
            }),
        }
    }
}
pub fn arg(args: &[Value], i: usize) -> Result<&Value> {
    args.get(i)
        .ok_or_else(|| Error::InvalidArgument(format!("missing argument {i}")).into())
}
pub fn expressions(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<Vec<Expr>> {
    let iterator = iter::of(c, value)?;
    let mut expressions = Vec::new();
    while let Some(value) = codec.next(&iterator)? {
        expressions.push(c.convert(&value)?);
    }
    Ok(expressions)
}
pub fn tuple(values: impl IntoIterator<Item = Expr>) -> Value {
    Value::Tuple(values.into_iter().map(Value::Expr).collect())
}

pub fn methods(
    c: &Ctx<'_>,
    name: &str,
    receiver: &Value,
    args: &[Value],
    codec: &dyn ArgumentCodec,
) -> Result<Option<Output>> {
    let e = || c.convert(receiver);
    let value = match name {
        "components" => Value::Dict(
            c.core
                .components(&e()?)?
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        ),
        "dot" => {
            let left = e()?;
            let right = arg(args, 0)?;
            let other = codec.converted(right)?;
            if bela_vector::is_vector(&left) {
                if other
                    .as_ref()
                    .is_some_and(|v| bela_vector::class(v) == Some(Compound::Del))
                {
                    return Ok(Some(Output::Directional(left)));
                }
            } else if !other
                .as_ref()
                .is_some_and(|v| bela_vector::family(v).is_some())
            {
                return Err(Error::Type(format!(
                    "Inner product is not defined for {} and Dyadics.",
                    c.host.type_repr(right)
                ))
                .into());
            }
            let other = other.ok_or_else(|| {
                Error::Type(format!(
                    "{} is not a vector, dyadic or del operator",
                    c.host.to_str(right).unwrap_or_else(|_| "?".into())
                ))
            })?;
            Value::Expr(c.core.vec_dot(&left, &other)?)
        }
        "normalize" => Value::Expr(c.core.vec_normalize(&e()?)?),
        "_projections" => tuple(bela_vector::legacy::projections(c.core, &e()?)?),
        "base_vector" | "base_dyadic" | "_base_instance" => {
            Value::Expr(bela_vector::legacy::base(c.core, &e()?))
        }
        "measure_number" | "_measure_number" => {
            Value::Expr(bela_vector::legacy::measure(c.core, &e()?))
        }
        "_sys" => bela_vector::legacy::component_system(c.core, &e()?)?
            .map(Value::Expr)
            .unwrap_or(Value::None),
        "doit" => Value::Expr(c.core.doit(&e()?)?),
        "map" | "diff" => {
            if name == "diff" {
                let iterator = iter::of(c, arg(args, 1)?)?;
                while let Some(value) = codec.next(&iterator)? {
                    if codec
                        .converted(&value)?
                        .is_some_and(|v| bela_vector::family(&v).is_some())
                    {
                        return Err(Error::Type("Invalid arg for differentiation".into()).into());
                    }
                }
            }
            let expression = e()?;
            let callback = arg(args, 0)?;
            Value::Expr(c.core.map_components(&expression, |part| {
                c.host
                    .call_kw_preserving(callback, vec![Value::Expr(part.clone())], vec![])
                    .and_then(|value| c.convert(&value))
                    .map_err(crate::NativeError::into_core)
            })?)
        }
        _ => return Ok(None),
    };
    Ok(Some(Output::Value(value)))
}

pub fn directional_value(c: &Ctx<'_>, direction: &Expr, args: &[Value]) -> Result<Value> {
    let field = c.convert(arg(args, 0)?)?;
    Ok(Value::Expr(
        c.core.directional_derivative(&field, direction)?,
    ))
}
pub fn invoke_with(
    c: &Ctx<'_>,
    name: &str,
    receiver: &Value,
    args: &[Value],
    codec: &dyn ArgumentCodec,
) -> Result<Output> {
    if let Some(value) = methods(c, name, receiver, args, codec)? {
        return Ok(value);
    }
    if let Some(value) = super::slim_vc1_vector_systems::systems(c, name, receiver, args, codec)? {
        return Ok(value);
    }
    if let Some(value) = super::slim_vc1_vector_regions::regions(c, name, receiver, args, codec)? {
        return Ok(Output::Value(value));
    }
    Err(Error::InvalidArgument(format!("unknown vector method {name:?}")).into())
}
static DIRECTIONAL: Op = Op::function(
    "_slim_vc1_directional",
    "sympy_bela._runtime._slim_vc1_directional",
    &[
        pos("_captures", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Expr,
    |c, a| {
        let captures = crate::context::readers::list(c, &a.value(0))?;
        directional_value(c, &c.convert(&captures[0])?, &a.varargs)
    },
)
.borrow_objects();

pub static METHOD: Op = Op::function(
    "_slim_vc1_vector_method",
    "sympy_bela._runtime._slim_vc1_vector_method",
    &[
        pos("name", Ty::Str),
        pos("obj", Ty::Any),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let codec = super::slim_vc1_geometry::NativeCodec(c);
        let name = c.string(&a.value(0), "name")?;
        invoke_with(c, &name, &a.value(1), &a.varargs, &codec).map(Output::native)
    },
)
.borrow_objects();
crate::register_ops! { METHOD, DIRECTIONAL }
