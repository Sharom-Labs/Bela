//! Fidelity through live Source operators, with the established native matrix math.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
const HOME: &str = "sympy.physics.quantum.density";
fn represented(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let density = base::global_value(c, HOME, "Density", Value::Class("Density".into()))?;
    if !c.host.instance_of(&value, &density)? {
        return Ok(value);
    }
    let function = base::global_value(
        c,
        HOME,
        "represent",
        Value::Builtin("_fidelity_represent85"),
    )?;
    if !matches!(function, Value::Builtin("_fidelity_represent85")) {
        return base::construct(c, &function, vec![value], vec![]);
    }
    let (expr, immutable) = c
        .core
        .represent_tracked(&c.sympify_expr(&value)?, &Default::default())?;
    let expr = Value::Expr(expr);
    Ok(match c.host.matrix(&expr) {
        Ok(matrix) => matrix_owner::values::from_arc(Arc::new((
            matrix,
            if immutable {
                crate::MatrixClass::ImmutableDense
            } else {
                crate::MatrixClass::MutableDense
            },
        ))),
        Err(_) => expr,
    })
}
fn matrix_type(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let matrix = base::global_value(c, HOME, "Matrix", Value::Class("MutableDenseMatrix".into()))?;
    c.host.instance_of(value, &matrix)
}
fn type_repr(c: &Ctx<'_>, value: &Value) -> String {
    if c.host.exports_containers() {
        return c.host.type_repr(value);
    }
    if let Value::Expr(expr) = value {
        return bela_printing::sympy_type_repr(expr);
    }
    if let Some(instance) = crate::object::instance::of(value)
        && let Ok(spec) = crate::object::instance::spec(&instance)
    {
        return format!("<class '{}'>", spec.key);
    }
    let name = c.host.type_name(value);
    let matrix_module = match name.as_str() {
        "MutableDenseMatrix" => Some("sympy.matrices.dense"),
        "MutableSparseMatrix" => Some("sympy.matrices.sparse"),
        "ImmutableDenseMatrix" | "ImmutableSparseMatrix" => Some("sympy.matrices.immutable"),
        _ => None,
    };
    if let Some(module) = matrix_module {
        return format!("<class '{module}.{name}'>");
    }
    if matches!(
        name.as_str(),
        "NoneType"
            | "int"
            | "float"
            | "bool"
            | "str"
            | "bytes"
            | "list"
            | "tuple"
            | "dict"
            | "set"
            | "frozenset"
    ) {
        c.host.type_repr(value)
    } else {
        bela_printing::sympy_class_repr(&name, false)
    }
}
fn half(c: &Ctx<'_>) -> Result<Value> {
    let singleton = base::global_value(c, HOME, "S", Value::Builtin("_fidelity_S85"))?;
    if matches!(singleton, Value::Builtin("_fidelity_S85")) {
        Ok(Value::Expr(c.core.rational(1, 2)?))
    } else {
        attr::get(c, &singleton, "Half")
    }
}
fn power(c: &Ctx<'_>, value: &Value, exponent: &Value) -> Result<Value> {
    c.host
        .binary_object("**", value, exponent)?
        .ok_or_else(|| bela_core::Error::Unsupported("runtime matrix power".into()).into())
}
fn fidelity(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = represented(c, a.value(0))?;
    let right = represented(c, a.value(1))?;
    if !matrix_type(c, &left)? || !matrix_type(c, &right)? {
        return Err(bela_core::Error::InvalidArgument(format!("state1 and state2 must be of type Density or Matrix received type={} for state1 and type={} for state2", type_repr(c,&left), type_repr(c,&right))).into());
    }
    if !c.host.exports_containers() {
        let left = bela_core::matrix_node::from_matrix(c.core, &c.host.matrix(&left)?);
        let right = bela_core::matrix_node::from_matrix(c.core, &c.host.matrix(&right)?);
        return Ok(Value::Expr(c.core.density_fidelity(&left, &right)?));
    }
    let shape_left = attr::get(c, &left, "shape")?;
    let shape_right = attr::get(c, &right, "shape")?;
    if c.truthy(&c.host.rich_compare("!=", &shape_left, &shape_right)?)?
        && c.truthy(&attr::get(c, &left, "is_square")?)?
    {
        return Err(bela_core::Error::InvalidArgument("The dimensions of both args should be equal and the matrix obtained should be a square matrix".into()).into());
    }
    let sqrt = power(c, &left, &half(c)?)?;
    // Tr is loaded before either multiplication or the second S.Half lookup.
    let trace = base::global_value(c, HOME, "Tr", Value::Class("Tr".into()))?;
    let first = crate::raw_ops::binary(c, crate::Arith::Mul, &sqrt, &right)?;
    let product = crate::raw_ops::binary(c, crate::Arith::Mul, &first, &sqrt)?;
    let product = power(c, &product, &half(c)?)?;
    let result = base::construct(c, &trace, vec![product], vec![])?;
    attr::call(c, &result, "doit", vec![])
}
pub static FIDELITY: Op = Op::function(
    "fidelity",
    "sympy.physics.quantum.density.fidelity",
    &[pos("state1", Ty::Any), pos("state2", Ty::Any)],
    Ty::Any,
    fidelity,
)
.borrow_objects();
crate::register_ops! { FIDELITY }
