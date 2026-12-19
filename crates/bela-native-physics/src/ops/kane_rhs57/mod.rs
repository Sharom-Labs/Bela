//! Kane RHS: live kinematic dictionary, solves and column assembly.
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use std::sync::Arc;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
/// Existing primitive matrix multiplication, otherwise ordinary runtime slots.
fn product(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if !c.host.exports_containers() && c.host.matrix(left).is_ok() {
        if let Some(value) = c.host.binary_object("*", left, right)? {
            return Ok(value);
        }
        let lhs = c.host.matrix(left)?;
        if let Ok(rhs) = c.host.matrix(right) {
            if lhs.cols != rhs.rows {
                return Err(crate::error::transport(
                    bela_core::matrix_data::MatrixError::Shape(format!(
                        "Matrix size mismatch: ({}, {}) * ({}, {}).",
                        lhs.rows, lhs.cols, rhs.rows, rhs.cols
                    )),
                ));
            }
            return c.host.matrix_classof(
                c.core,
                left,
                right,
                c.core.matrix_multiply(&lhs, &rhs, None),
            );
        }
        let scalar = c.convert(right)?;
        return c.host.matrix_classof(
            c.core,
            left,
            left,
            c.core.matrix_scalar_mul(&lhs, &scalar, false),
        );
    }
    raw_ops::binary(c, Arith::Mul, left, right)
}
fn rhs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let zeros = base::global_value(
        c,
        "sympy.physics.mechanics.kane",
        "zeros",
        Value::Builtin("_kane_zeros57"),
    )?;
    let nq = slot::len(c, &attr::get(c, &this, "q")?)?;
    let nu = slot::len(c, &attr::get(c, &this, "u")?)?;
    let size = nq
        .checked_add(nu)
        .ok_or_else(|| bela_core::Error::Overflow("matrix size overflow".into()))?;
    // Primitive C matrices are snapshots, not mutable host objects. Assemble
    // their column using the existing native matrix representation, not a new
    // object model. Hosted zeros results keep their actual item-assignment slots.
    let mut native =
        matches!(zeros, Value::Builtin("_kane_zeros57")).then(|| vec![c.core.zero(); size]);
    let result = if native.is_some() {
        Value::None
    } else {
        base::construct(
            c,
            &zeros,
            vec![Value::int(size as i64), Value::int(1)],
            vec![],
        )?
    };
    let kdes = attr::call(c, &this, "kindiffdict", vec![])?;
    let q = attr::get(c, &this, "q")?;
    let it = iter::of(c, &q)?;
    let mut index = 0;
    while let Some(qi) = c.host.next_item(&it)? {
        let derivative = attr::call(c, &qi, "diff", vec![])?;
        let value = slot::get_item(c, &kdes, &derivative)?;
        if let Some(items) = &mut native {
            let target = items
                .get_mut(index)
                .ok_or_else(|| bela_core::Error::Index("Index out of range".into()))?;
            *target = c.sympify_expr(&value)?;
        } else {
            slot::set_item(c, &result, Value::int(index as i64), value)?;
        }
        index += 1;
    }
    let method = a.value(1);
    let matrix = attr::get(c, &this, "mass_matrix")?;
    let solved = if c.host.same_object(&method, &Value::None) {
        let solve = attr::get(c, &matrix, "LUsolve")?;
        let forcing = attr::get(c, &this, "forcing")?;
        base::construct(c, &solve, vec![forcing], vec![])?
    } else {
        let inv = attr::get(c, &matrix, "inv")?;
        let inverse = base::construct(
            c,
            &inv,
            vec![method],
            vec![("try_block_diag".into(), Value::Bool(true))],
        )?;
        let forcing = attr::get(c, &this, "forcing")?;
        product(c, &inverse, &forcing)?
    };
    let start = slot::len(c, &attr::get(c, &this, "q")?)?;
    if let Some(mut data) = native {
        let tail = c.host.matrix(&solved)?;
        let start = start.min(size);
        if tail.cols != 1 || tail.rows != size - start {
            return Err(crate::error::transport(bela_core::matrix_data::MatrixError::Shape("The Matrix `value` doesn't have the same dimensions as the in sub-Matrix given by `key`.".into())));
        }
        data[start..].clone_from_slice(&tail.data);
        return Ok(matrix_owner::values::from_arc(Arc::new((
            bela_core::matrix_data::Matrix::new(size, 1, data),
            crate::MatrixClass::MutableDense,
        ))));
    }
    let slice = Value::Slice(Arc::new(crate::slice::Slice {
        start: Value::int(start as i64),
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    slot::set_item(c, &result, Value::Tuple(vec![slice, Value::int(0)]), solved)?;
    Ok(result)
}
pub static RHS: Op = Op::method(
    "KanesMethod.rhs",
    "sympy.physics.mechanics.kane.KanesMethod.rhs",
    "KanesMethod",
    &[pos("self", Ty::Any), opt("inv_method", Ty::Any, Lit::None)],
    Ty::Any,
    rhs,
)
.borrow_objects();
crate::register_ops! {RHS}
