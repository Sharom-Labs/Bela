//! Pure-vector quaternion coplanarity, parallelism and orthogonality.

use super::quaternion_wrappers11::global;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static QUATERNION_VECTOR_COPLANAR: Op = Op::method(
    "Quaternion.vector_coplanar",
    "sympy.algebras.quaternion.Quaternion.vector_coplanar",
    "Quaternion",
    &[
        pos("cls", Ty::Any),
        pos("q1", Ty::Any),
        pos("q2", Ty::Any),
        pos("q3", Ty::Any),
    ],
    Ty::Any,
    coplanar,
)
.classmethod()
.borrow_objects();
pub static QUATERNION_PARALLEL: Op = Op::method(
    "Quaternion.parallel",
    "sympy.algebras.quaternion.Quaternion.parallel",
    "Quaternion",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| pair(c, a, false),
)
.borrow_objects();
pub static QUATERNION_ORTHOGONAL: Op = Op::method(
    "Quaternion.orthogonal",
    "sympy.algebras.quaternion.Quaternion.orthogonal",
    "Quaternion",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| pair(c, a, true),
)
.borrow_objects();

pub fn not_pure(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let function = global(c, "fuzzy_not", Value::Builtin("fuzzy_not"))?;
    let pure = attr::call(c, value, "is_pure", vec![])?;
    let result = if matches!(function, Value::Builtin("fuzzy_not")) {
        if c.host.same_object(&pure, &Value::None) {
            Value::None
        } else {
            Value::Bool(!c.truthy(&pure)?)
        }
    } else {
        base::construct(c, &function, vec![pure], vec![])?
    };
    c.truthy(&result)
}
pub fn coplanar(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let values = [a.value(1), a.value(2), a.value(3)];
    for value in &values {
        if not_pure(c, value)? {
            return Err(Error::InvalidArgument("The given quaternions must be pure".into()).into());
        }
    }
    let constructor = global(c, "Matrix", Value::None)?;
    let mut rows = Vec::new();
    for value in values {
        let mut row = Vec::new();
        for field in ["b", "c", "d"] {
            row.push(attr::get(c, &value, field)?);
        }
        rows.push(row);
    }
    let determinant = if matches!(constructor, Value::None) {
        let entries = rows
            .iter()
            .flatten()
            .map(|value| c.sympify_expr(value))
            .collect::<Result<Vec<_>>>()?;
        let matrix = crate::owner::native_construct(
            "matrix.result",
            crate::owner::snapshot(
                "matrix.storage-read",
                bela_core::matrix_data::Matrix::new(3, 3, entries),
            ),
            &[Value::str("MutableDense")],
        );
        let op = crate::find("MatrixBase.det").expect("shared matrix determinant");
        c.host.call_operation(c, op, vec![matrix])?
    } else {
        let rows = Value::List(rows.into_iter().map(Value::List).collect());
        let matrix = base::construct(c, &constructor, vec![rows], vec![])?;
        attr::call(c, &matrix, "det", vec![])?
    };
    attr::get(c, &determinant, "is_zero")
}
pub fn pair(c: &Ctx<'_>, a: &Args, orthogonal: bool) -> Result<Value> {
    let left = a.value(0);
    let right = a.value(1);
    if not_pure(c, &left)? || not_pure(c, &right)? {
        let message = if orthogonal {
            "The given quaternions must be pure"
        } else {
            "The provided quaternions must be pure"
        };
        return Err(Error::InvalidArgument(message.into()).into());
    }
    let forward = super::quaternion_mul::multiply(c, left.clone(), right.clone())?;
    let reverse = super::quaternion_mul::multiply(c, right, left)?;
    let result =
        super::quaternion_arc::binary(c, if orthogonal { "+" } else { "-" }, forward, reverse)?;
    attr::call(c, &result, "is_zero_quaternion", vec![])
}

crate::register_ops! { QUATERNION_VECTOR_COPLANAR, QUATERNION_PARALLEL, QUATERNION_ORTHOGONAL, }
