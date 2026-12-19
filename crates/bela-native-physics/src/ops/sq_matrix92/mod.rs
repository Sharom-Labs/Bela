//! Second-quantization matrix elements over the actual basis/container protocols.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use num_bigint::BigInt;
use std::sync::{Arc, Mutex};
const HOME: &str = "sympy.physics.secondquant";

fn length(c: &Ctx<'_>, basis: &Value) -> Result<Value> {
    let len = base::global_value(c, HOME, "len", Value::Builtin("_sq_len92"))?;
    if matches!(len, Value::Builtin("_sq_len92")) {
        return Ok(Value::Int(BigInt::from(slot::len(c, basis)?).into()));
    }
    base::construct(c, &len, vec![basis.clone()], vec![])
}
fn indices(c: &Ctx<'_>, basis: &Value) -> Result<Value> {
    // Source captures range before evaluating its len(basis) argument.
    let range = base::global_value(c, HOME, "range", Value::Builtin("_sq_range92"))?;
    let size = length(c, basis)?;
    if !matches!(range, Value::Builtin("_sq_range92")) {
        return iter::of(c, &base::construct(c, &range, vec![size], vec![])?);
    }
    let end = c.host.index_integer(&size)?.to_big();
    let mut next = BigInt::from(0);
    Ok(Value::Iter(Arc::new(Mutex::new(Box::new(move || {
        if next >= end {
            return Ok(None);
        }
        let index = next.clone();
        next += 1;
        Ok(Some(Value::Int(index.into())))
    })))))
}
fn multiply(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && matches!(left, Value::Expr(_))
        && matches!(right, Value::Expr(_) | Value::Int(_) | Value::Float(_))
    {
        return Ok(Value::Expr(
            c.core
                .sq_mul(&c.sympify_expr(left)?, &c.sympify_expr(right)?)?,
        ));
    }
    crate::raw_ops::binary(c, crate::Arith::Mul, left, right)
}
fn matrix_rep(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = a.value(0);
    let basis = a.value(1);
    let zeros = base::global_value(c, HOME, "zeros", Value::Builtin("_sq_zeros92"))?;
    let size = length(c, &basis)?;
    let matrix = if matches!(zeros, Value::Builtin("_sq_zeros92")) {
        let zeros = crate::find("zeros").expect("registered N17 operation");
        let matrix = zeros.run(
            c,
            &crate::bind::bind(zeros, vec![size], Vec::<(String, Value)>::new())?,
        )?;
        let mutable = crate::find("_mutable_matrix").expect("registered N17 operation");
        mutable.run(
            c,
            &crate::bind::bind(mutable, vec![matrix], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &zeros, vec![size], vec![])?
    };
    let rows = indices(c, &basis)?;
    while let Some(i) = c.host.next_object(&rows)? {
        let columns = indices(c, &basis)?;
        while let Some(j) = c.host.next_object(&columns)? {
            let apply =
                base::global_value(c, HOME, "apply_operators", Value::Builtin("_sq_apply92"))?;
            let dagger = base::global_value(c, HOME, "Dagger", Value::Builtin("_sq_dagger92"))?;
            let ket = slot::get_item(c, &basis, &i)?;
            let bra = if matches!(dagger, Value::Builtin("_sq_dagger92")) {
                Value::Expr(c.core.sq_dagger(&c.sympify_expr(&ket)?)?)
            } else {
                base::construct(c, &dagger, vec![ket], vec![])?
            };
            let product = multiply(c, &bra, &op)?;
            let ket = slot::get_item(c, &basis, &j)?;
            let product = multiply(c, &product, &ket)?;
            let value = if matches!(apply, Value::Builtin("_sq_apply92")) {
                Value::Expr(c.core.sq_apply_operators(&c.sympify_expr(&product)?)?)
            } else {
                base::construct(c, &apply, vec![product], vec![])?
            };
            if !c.host.exports_containers()
                && let Value::Shared(object) = &matrix
                && let Some(storage) = object.typed::<bela_core::matrix_data::MatrixStorage>()
            {
                // Closed C transport owns the same mutable matrix storage;
                // unlike a hosted matrix it has no runtime __setitem__ slot.
                let row = c.index(&i, "matrix row")?;
                let col = c.index(&j, "matrix column")?;
                let value = c.sympify_expr(&value)?;
                let mut storage = storage
                    .lock()
                    .map_err(|_| bela_core::Error::Type("shared matrix state poisoned".into()))?;
                if row < 0
                    || col < 0
                    || row as usize >= storage.rows
                    || col as usize >= storage.cols
                {
                    return Err(bela_core::Error::Index("matrix index out of range".into()).into());
                }
                storage.set(row as usize, col as usize, value);
            } else {
                slot::set_item(c, &matrix, Value::Tuple(vec![i.clone(), j]), value)?;
            }
        }
    }
    Ok(matrix)
}
pub static MATRIX_REP: Op = Op::function(
    "matrix_rep",
    "sympy.physics.secondquant.matrix_rep",
    &[pos("op", Ty::Any), pos("basis", Ty::Any)],
    Ty::Any,
    matrix_rep,
)
.borrow_objects();
crate::register_ops! { MATRIX_REP }
