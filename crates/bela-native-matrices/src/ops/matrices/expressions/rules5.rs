//! Small matrix-expression rules, shared by the C and Python adapters.
use crate::op::{Ty, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
use bela_matrices::expressions::{self as mx};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

pub static VALIDATE: Op = Op::function(
    "validate",
    "sympy.matrices.expressions.kronecker.validate",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    validate,
)
.borrow_objects();
pub static MATCHING_SHAPE: Op = Op::method(
    "KroneckerProduct.has_matching_shape",
    "sympy.matrices.expressions.kronecker.KroneckerProduct.has_matching_shape",
    "KroneckerProduct",
    &[pos("self", Ty::Basic), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| structure(c, a, true),
);
pub static STRUCTURALLY_EQUAL: Op = Op::method(
    "KroneckerProduct.structurally_equal",
    "sympy.matrices.expressions.kronecker.KroneckerProduct.structurally_equal",
    "KroneckerProduct",
    &[pos("self", Ty::Basic), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| structure(c, a, false),
);
fn structure(c: &Ctx<'_>, a: &Args, matching: bool) -> Result<Value> {
    let x = a.expr(c, 0)?;
    // Do not sympify other: SymPy first checks its actual matrix class.
    let Value::Expr(y) = a.value(1) else {
        return Ok(Value::Bool(false));
    };
    if !mx::is(&y, mx::MatClass::KroneckerProduct) {
        return Ok(Value::Bool(false));
    }
    let compatible = |x: &bela_core::Expr, y: &bela_core::Expr| -> Result<bool> {
        let xs = mx::shape(x)?;
        let ys = mx::shape(y)?;
        Ok(if matching { xs.1 == ys.0 } else { xs == ys })
    };
    if !compatible(&x, &y)? || x.args().len() != y.args().len() {
        return Ok(Value::Bool(false));
    }
    for (left, right) in x.args().iter().zip(y.args()) {
        if !compatible(left, right)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}
fn validate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for v in &a.varargs {
        let matrix = match v {
            Value::Expr(e) => mx::is_matrix(e),
            _ => c.host.truthy(&c.host.get_attr(v, "is_Matrix")?)?,
        };
        if !matrix {
            return Err(Error::Type("Mix of Matrix and Scalar symbols".into()).into());
        }
    }
    Ok(Value::None)
}

pub static HADAMARD_CANONICALIZE: Op = Op::function(
    "hadamard.canonicalize",
    "sympy.matrices.expressions.hadamard.canonicalize",
    &[pos("x", Ty::Basic)],
    Ty::Any,
    |c, a| Ok(Value::Expr(mx::hadamard::canonicalize(&a.expr(c, 0)?)?)),
);
pub static ADD_MERGE_EXPLICIT: Op = Op::function(
    "matadd.merge_explicit",
    "sympy.matrices.expressions.matadd.merge_explicit",
    &[pos("matadd", Ty::Basic)],
    Ty::Any,
    |c, a| Ok(Value::Expr(mx::matadd::merge_explicit(&a.expr(c, 0)?)?)),
);
pub static ADD_COMBINE: Op = Op::function(
    "matadd.combine",
    "sympy.matrices.expressions.matadd.combine",
    &[pos("cnt", Ty::Any), pos("mat", Ty::Any)],
    Ty::Any,
    |c, a| {
        let count = a.value(0);
        let matrix = a.value(1);
        if c.host.eq(&count, &Value::int(1))? {
            return Ok(matrix);
        }
        if !matches!(count, Value::Foreign(_)) && !matches!(matrix, Value::Foreign(_)) {
            if let Some(value) = repeat(c, &count, &matrix)? {
                return Ok(value);
            }
            if let Some(value) = repeat(c, &matrix, &count)? {
                return Ok(value);
            }
        }
        let closed_matrix = matrix_owner::get(&(&matrix)).is_some()
            || matches!(&matrix, Value::Shared(owner) if owner.typed::<bela_core::matrix_data::MatrixStorage>().is_some());
        if !c.host.exports_containers() && closed_matrix {
            let data = c.host.matrix(&matrix)?;
            let scalar = c.sympify_expr(&count)?;
            let class = match &matrix {
                Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => { let value = matrix_owner::values::borrow(&__matrix).expect("matrix reader"); value.1 },
                Value::Shared(owner) if owner.kind() == "MutableSparseMatrix" => crate::MatrixClass::MutableSparse,
                _ => crate::MatrixClass::MutableDense,
            };
            return Ok(matrix_owner::values::from_arc(std::sync::Arc::new((
                c.core.matrix_scalar_mul(&data, &scalar, true), class,
            ))));
        }
        crate::ops::polys::elements::operators::binary(
            c,
            crate::ops::polys::elements::operators::Arith::Mul,
            &count,
            &matrix,
        )
    },
)
.borrow_objects();

fn repeat(c: &Ctx<'_>, sequence: &Value, factor: &Value) -> Result<Option<Value>> {
    if !matches!(
        sequence,
        Value::List(_) | Value::Tuple(_) | Value::Str(_) | Value::Bytes(_)
    ) {
        return Ok(None);
    }
    if !c.host.supports_index(factor)? {
        return Err(Error::Type(format!(
            "can't multiply sequence by non-int of type '{}'",
            c.host.type_name(factor)
        ))
        .into());
    }
    let n = c
        .host
        .index_integer(factor)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("cannot fit 'int' into an index-sized integer".into()))?
        .max(0) as usize;
    let len = match sequence {
        Value::List(xs) | Value::Tuple(xs) => xs.len(),
        Value::Str(s) => s.len(),
        Value::Bytes(xs) => xs.len(),
        _ => unreachable!(),
    };
    let size = len
        .checked_mul(n)
        .filter(|n| *n <= isize::MAX as usize)
        .ok_or(Error::Memory)?;
    let value = match sequence {
        Value::List(xs) | Value::Tuple(xs) => {
            let mut out = Vec::new();
            out.try_reserve_exact(size).map_err(|_| Error::Memory)?;
            if !xs.is_empty() {
                for _ in 0..n {
                    out.extend(xs.iter().cloned());
                }
            }
            if matches!(sequence, Value::List(_)) {
                Value::List(out)
            } else {
                Value::Tuple(out)
            }
        }
        Value::Str(s) => {
            let mut out = String::new();
            out.try_reserve_exact(size).map_err(|_| Error::Memory)?;
            if !s.is_empty() {
                for _ in 0..n {
                    out.push_str(s);
                }
            }
            Value::str(&out)
        }
        Value::Bytes(xs) => {
            let mut out = Vec::new();
            out.try_reserve_exact(size).map_err(|_| Error::Memory)?;
            if !xs.is_empty() {
                for _ in 0..n {
                    out.extend_from_slice(xs);
                }
            }
            Value::Bytes(out.into())
        }
        _ => unreachable!(),
    };
    Ok(Some(value))
}

pub static COMPANION_AS_EXPLICIT: Op = Op::alias(
    &super::MATRIXEXPR_AS_EXPLICIT,
    "CompanionMatrix.as_explicit",
    "sympy.matrices.expressions.companion.CompanionMatrix.as_explicit",
    "CompanionMatrix",
);
pub static COMPANION_VALUE: Op = Op::function(
    "_companion_matrix",
    "sympy_bela._runtime.companion_matrix",
    &[pos("poly", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Expr(mx::companion::new(c.core, &a.expr(c, 0)?)?)),
);
