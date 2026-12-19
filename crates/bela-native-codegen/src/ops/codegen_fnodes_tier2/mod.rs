//! Shared-table operations of `sympy.codegen.fnodes` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::codegen_ast_tier2::arguments::{NativeEnv, argument};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::iter;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::value::Value;
use bela_codegen::fnodes;

/// `array(symbol, dim, intent=None, *, attrs=(), value=None, type=None)`
pub static ARRAY: Op = Op::function(
    "codegen.fnodes.array",
    "sympy.codegen.fnodes.array",
    &[
        pos("symbol", Ty::Any),
        pos("dim", Ty::Any),
        opt("intent", Ty::Any, Lit::None),
        kwonly("attrs", Ty::Any, Lit::EmptyTuple),
        kwonly("value", Ty::Any, Lit::None),
        kwonly("type", Ty::Any, Lit::None),
    ],
    Ty::Any,
    array,
);

fn array(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let env = NativeEnv::new(c);
    let attrs = iter::items(c, &a.value(3))?
        .iter()
        .map(|v| argument(c, v))
        .collect::<Result<Vec<_>>>()?;
    env.finish(fnodes::array(
        c.core,
        argument(c, &a.value(0))?,
        argument(c, &a.value(1))?,
        argument(c, &a.value(2))?,
        attrs,
        argument(c, &a.value(4))?,
        argument(c, &a.value(5))?,
        &env,
    ))
}

/// `dimension(*args)`
pub static DIMENSION: Op = Op::function(
    "codegen.fnodes.dimension",
    "sympy.codegen.fnodes.dimension",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    dimension,
);

fn dimension(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let env = NativeEnv::new(c);
    let args = a
        .varargs
        .iter()
        .map(|v| argument(c, v))
        .collect::<Result<Vec<_>>>()?;
    env.finish(fnodes::dimension(c.core, args, &env))
}

/// `size(array, dim=None, kind=None)`
pub static SIZE: Op = Op::function(
    "codegen.fnodes.size",
    "sympy.codegen.fnodes.size",
    &[
        pos("array", Ty::Any),
        opt("dim", Ty::Any, Lit::None),
        opt("kind", Ty::Any, Lit::None),
    ],
    Ty::Any,
    size,
);

fn size(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    intrinsic(c, a, "size", 1)
}

/// `bind_C(name=None)`
pub static BIND_C: Op = Op::function(
    "codegen.fnodes.bind_C",
    "sympy.codegen.fnodes.bind_C",
    &[opt("name", Ty::Any, Lit::None)],
    Ty::Any,
    bind_c,
);

fn bind_c(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let name =
        if c.truthy(&value)? {
            let text = c.string_value(&value).or_else(|| {
                c.convert(&value).ok().and_then(|e| {
                    (bela_codegen::codegen_class(&e) == Some(bela_codegen::CodegenClass::String))
                        .then(|| bela_codegen::text(&e).map(str::to_owned))
                        .flatten()
                })
            });
            Some(text.ok_or_else(|| {
                bela_core::Error::Type("Argument text is not a string type.".into())
            })?)
        } else {
            None
        };
    Ok(Value::Expr(fnodes::bind_c(c.core, name.as_deref())))
}

/// `allocated(array)`
pub static ALLOCATED: Op = Op::function(
    "codegen.fnodes.allocated",
    "sympy.codegen.fnodes.allocated",
    &[pos("array", Ty::Any)],
    Ty::Any,
    allocated,
);

fn allocated(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    intrinsic(c, a, "allocated", 1)
}

/// `lbound(array, dim=None, kind=None)`
pub static LBOUND: Op = Op::function(
    "codegen.fnodes.lbound",
    "sympy.codegen.fnodes.lbound",
    &[
        pos("array", Ty::Any),
        opt("dim", Ty::Any, Lit::None),
        opt("kind", Ty::Any, Lit::None),
    ],
    Ty::Any,
    lbound,
);

fn lbound(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    intrinsic(c, a, "lbound", 1)
}

/// `ubound(array, dim=None, kind=None)`
pub static UBOUND: Op = Op::function(
    "codegen.fnodes.ubound",
    "sympy.codegen.fnodes.ubound",
    &[
        pos("array", Ty::Any),
        opt("dim", Ty::Any, Lit::None),
        opt("kind", Ty::Any, Lit::None),
    ],
    Ty::Any,
    ubound,
);

fn ubound(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    intrinsic(c, a, "ubound", 1)
}

/// `shape(source, kind=None)`
pub static SHAPE: Op = Op::function(
    "codegen.fnodes.shape",
    "sympy.codegen.fnodes.shape",
    &[pos("source", Ty::Any), opt("kind", Ty::Any, Lit::None)],
    Ty::Any,
    shape,
);

fn shape(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    intrinsic(c, a, "shape", 1)
}

/// `reshape(source, shape, pad=None, order=None)`
pub static RESHAPE: Op = Op::function(
    "codegen.fnodes.reshape",
    "sympy.codegen.fnodes.reshape",
    &[
        pos("source", Ty::Any),
        pos("shape", Ty::Any),
        opt("pad", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    reshape,
);

fn reshape(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    intrinsic(c, a, "reshape", 2)
}

crate::register_ops! {
    ARRAY,
    DIMENSION,
    SIZE,
    BIND_C,
    ALLOCATED,
    LBOUND,
    UBOUND,
    SHAPE,
    RESHAPE,
}

fn intrinsic(c: &Ctx<'_>, a: &Args, name: &str, required: usize) -> Result<Value> {
    let env = NativeEnv::new(c);
    let values = (0..a.op.params.len())
        .map(|i| argument(c, &a.value(i)))
        .collect::<Result<Vec<_>>>()?;
    env.finish(fnodes::intrinsic(
        c.core,
        name,
        values[..required].to_vec(),
        values[required..].to_vec(),
        &env,
    ))
}
