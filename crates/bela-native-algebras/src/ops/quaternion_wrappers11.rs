//! Shared-table operations of `sympy.algebras.quaternion` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::raw_ops;
use crate::value::Value;
use std::sync::Arc;
use bela_core::Error;
pub const MODULE: &str = "sympy.algebras.quaternion";

/// `scalar_part(self)`
pub static QUATERNION_SCALAR_PART: Op = Op::method(
    "Quaternion.scalar_part",
    "sympy.algebras.quaternion.Quaternion.scalar_part",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_scalar_part,
)
.borrow_objects();

pub fn quaternion_scalar_part(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "a")
}

/// `vector_part(self)`
pub static QUATERNION_VECTOR_PART: Op = Op::method(
    "Quaternion.vector_part",
    "sympy.algebras.quaternion.Quaternion.vector_part",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_vector_part,
)
.borrow_objects();

pub fn quaternion_vector_part(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    let this = a.value(0);
    let args = vec![
        Value::int(0),
        attr::get(c, &this, "b")?,
        attr::get(c, &this, "c")?,
        attr::get(c, &this, "d")?,
    ];
    call(c, &constructor, args)
}

/// `norm(self)`
pub static QUATERNION_NORM: Op = Op::method(
    "Quaternion.norm",
    "sympy.algebras.quaternion.Quaternion.norm",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_norm,
)
.borrow_objects();

pub fn quaternion_norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let norm = attr::get(c, &this, "_norm")?;
    if !c.host.same_object(&norm, &Value::None) {
        return attr::get(c, &this, "_norm");
    }
    let sqrt = global(c, "sqrt", Value::Builtin("sqrt"))?;
    let trigsimp = global(c, "trigsimp", Value::Builtin("trigsimp"))?;
    let mut total = square(c, attr::get(c, &this, "a")?)?;
    for name in ["b", "c", "d"] {
        let part = square(c, attr::get(c, &this, name)?)?;
        total = raw_ops::binary(c, crate::Arith::Add, &total, &part)?;
    }
    let simplified = call(c, &trigsimp, vec![total])?;
    call(c, &sqrt, vec![simplified])
}

/// `is_pure(self)`
pub static QUATERNION_IS_PURE: Op = Op::method(
    "Quaternion.is_pure",
    "sympy.algebras.quaternion.Quaternion.is_pure",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_is_pure,
)
.borrow_objects();

pub fn quaternion_is_pure(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let scalar = attr::get(c, &a.value(0), "a")?;
    attr::get(c, &scalar, "is_zero")
}

/// `is_zero_quaternion(self)`
pub static QUATERNION_IS_ZERO_QUATERNION: Op = Op::method(
    "Quaternion.is_zero_quaternion",
    "sympy.algebras.quaternion.Quaternion.is_zero_quaternion",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_is_zero_quaternion,
)
.borrow_objects();

pub fn quaternion_is_zero_quaternion(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let norm = attr::call(c, &a.value(0), "norm", vec![])?;
    attr::get(c, &norm, "is_zero")
}

/// `angle(self)`
pub static QUATERNION_ANGLE: Op = Op::method(
    "Quaternion.angle",
    "sympy.algebras.quaternion.Quaternion.angle",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_angle,
)
.borrow_objects();

pub fn quaternion_angle(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let atan2 = global(c, "atan2", Value::Class("atan2".into()))?;
    let vector = attr::call(c, &a.value(0), "vector_part", vec![])?;
    let norm = attr::call(c, &vector, "norm", vec![])?;
    let scalar = attr::call(c, &a.value(0), "scalar_part", vec![])?;
    let angle = call(c, &atan2, vec![norm, scalar])?;
    raw_ops::binary(c, crate::Arith::Mul, &Value::int(2), &angle)
}

/// `mensor(self)`
pub static QUATERNION_MENSOR: Op = Op::method(
    "Quaternion.mensor",
    "sympy.algebras.quaternion.Quaternion.mensor",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    quaternion_mensor,
)
.borrow_objects();

pub fn quaternion_mensor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ln = global(c, "ln", Value::Class("log".into()))?;
    let norm = attr::call(c, &a.value(0), "norm", vec![])?;
    call(c, &ln, vec![norm])
}

/// `to_Matrix(self, vector_only=False)`
pub static QUATERNION_TO_MATRIX: Op = Op::method(
    "Quaternion.to_Matrix",
    "sympy.algebras.quaternion.Quaternion.to_Matrix",
    "Quaternion",
    &[
        pos("self", Ty::Any),
        opt("vector_only", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    quaternion_to_matrix,
)
.borrow_objects();

pub fn quaternion_to_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector_only = c.host.truthy(&a.value(1))?;
    let constructor = global(c, "Matrix", Value::None)?;
    let args = attr::get(c, &a.value(0), "args")?;
    let args = if vector_only {
        slot::get_item(
            c,
            &args,
            &Value::Slice(Arc::new(crate::slice::Slice {
                start: Value::int(1),
                stop: Value::None,
                step: Value::None,
                original: None,
            })),
        )?
    } else {
        args
    };
    if c.host.exports_containers() {
        return c.host.call_object(&constructor, vec![args]);
    }
    let values = c.host.tuple_items(&c.host.tuple_value(&args)?)?;
    let data = values
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let rows = data.len();
    Ok(crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot(
            "matrix.storage-read",
            bela_core::matrix_data::Matrix::new(rows, 1, data),
        ),
        &[Value::str("MutableDense")],
    ))
}

/// `from_Matrix(cls, elements)`
pub static QUATERNION_FROM_MATRIX: Op = Op::method(
    "Quaternion.from_Matrix",
    "sympy.algebras.quaternion.Quaternion.from_Matrix",
    "Quaternion",
    &[pos("cls", Ty::Any), pos("elements", Ty::Any)],
    Ty::Any,
    quaternion_from_matrix,
)
.classmethod()
.borrow_objects();

pub fn quaternion_from_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let elements = a.value(1);
    let length = slot::len(c, &elements)?;
    if length != 3 && length != 4 {
        return Err(Error::InvalidArgument(format!(
            "Input elements must have length 3 or 4, got {length} elements"
        ))
        .into());
    }
    let constructor = global(
        c,
        "Quaternion",
        Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
    )?;
    let prefix = if length == 3 {
        vec![Value::int(0)]
    } else {
        vec![]
    };
    let kwargs =
        Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
    if let Some(result) = c
        .host
        .call_expanded(&constructor, prefix.clone(), &elements, &kwargs)?
    {
        return Ok(result);
    }
    let mut args = prefix;
    args.extend(base::star_items(c, &constructor, &elements)?);
    call(c, &constructor, args)
}

crate::register_ops! {
    QUATERNION_SCALAR_PART,
    QUATERNION_VECTOR_PART,
    QUATERNION_NORM,
    QUATERNION_IS_PURE,
    QUATERNION_IS_ZERO_QUATERNION,
    QUATERNION_ANGLE,
    QUATERNION_MENSOR,
    QUATERNION_TO_MATRIX,
    QUATERNION_FROM_MATRIX,
}

pub fn global(c: &Ctx<'_>, name: &str, native: Value) -> Result<Value> {
    base::global_value(c, MODULE, name, native)
}

pub use crate::object::math_argument::math_argument;
pub fn square(c: &Ctx<'_>, value: Value) -> Result<Value> {
    raw_ops::square(c, &math_argument(c, value)?)
}
pub fn call(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    let args = args
        .into_iter()
        .map(|value| math_argument(c, value))
        .collect::<Result<Vec<_>>>()?;
    if !c.host.exports_containers()
        && let Some(result) = crate::object::callable::call(c, function, &args, &[])
    {
        return result;
    }
    c.call_value(function, args)
}

// The Python class already inherits Expr's printable slots. Native Basic-backed
// values also need these inherited slots in their ClassSpec; formatting itself
// remains the existing mathematical expression printer, not object state.
// These are vtable entries only, deliberately NOT register_ops!: SymPy's
// Quaternion inherits these methods, so they are not Quaternion public operations.
pub static QUATERNION_STR: Op = Op::method(
    "Quaternion.__str__",
    "sympy.algebras.quaternion.Quaternion.__str__",
    "_QuaternionNativePrinting",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&c.basic(&a.value(0))?.to_string())),
)
.borrow_objects();
pub static QUATERNION_REPR: Op = Op::method(
    "Quaternion.__repr__",
    "sympy.algebras.quaternion.Quaternion.__repr__",
    "_QuaternionNativePrinting",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&c.basic(&a.value(0))?.to_string())),
)
.borrow_objects();
