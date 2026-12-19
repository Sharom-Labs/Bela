//! Result-class selection from live priorities and nominal array metadata.
use crate::object::{attr, compare};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

pub static CLASSOF: Op = Op::function(
    "classof",
    "sympy.matrices.matrixbase.classof",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    classof,
)
.borrow_objects();
crate::register_ops! { CLASSOF, }

/// Concrete matrix value transports already declare their storage class.
/// This is that codec's class metadata, not a probe of arbitrary user objects.
pub(crate) use matrix_owner::values::matrix_kind;

fn matrix_metadata(value: &Value) -> Option<(i64, &'static str)> {
    use crate::MatrixClass as M;
    Some(match matrix_kind(value)? {
        M::MutableSparse => (3, "sympy.matrices.sparse.MutableSparseMatrix"),
        M::ImmutableDense => (8, "sympy.matrices.immutable.ImmutableDenseMatrix"),
        M::ImmutableSparse => (9, "sympy.matrices.immutable.ImmutableSparseMatrix"),
        _ => (4, "sympy.matrices.dense.MutableDenseMatrix"),
    })
}
fn priority(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some((priority, _)) = matrix_metadata(value)
    {
        return Ok(Value::int(priority));
    }
    Ok(c.host
        .optional_attribute(value, "_class_priority")?
        .unwrap_or(Value::None))
}
fn class(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some((_, class)) = matrix_metadata(value)
    {
        return Ok(Value::Class(class.into()));
    }
    if !c.host.exports_containers()
        && matches!(
            value,
            Value::None
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::Str(_)
                | Value::List(_)
                | Value::Tuple(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
        )
    {
        return c.host.class_of(value);
    }
    attr::get(c, value, "__class__")
}
fn classof(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = a.value(0);
    let right = a.value(1);
    let pa = priority(c, &left)?;
    let pb = priority(c, &right)?;
    if !compare::equal(c, &Value::None, &pa)? && !compare::equal(c, &Value::None, &pb)? {
        let pa = priority(c, &left)?;
        let pb = priority(c, &right)?;
        return class(
            c,
            if c.host.compare(">", &pa, &pb)? {
                &left
            } else {
                &right
            },
        );
    }
    let array =
        c.host
            .module_namespace_value("numpy", "ndarray", Value::Class("numpy.ndarray".into()));
    match array {
        Ok(array) => {
            if c.host.instance_of(&left, &array)? {
                return class(c, &right);
            }
            if c.host.instance_of(&right, &array)? {
                return class(c, &left);
            }
        }
        Err(e)
            if matches!(
                crate::error::exception_class(&e),
                Some("ImportError" | "ModuleNotFoundError")
            ) => {}
        Err(e) => return Err(e),
    }
    let left = c.host.to_str(&class(c, &left)?)?;
    let right = c.host.to_str(&class(c, &right)?)?;
    Err(bela_core::Error::Type(format!("Incompatible classes {left}, {right}")).into())
}
