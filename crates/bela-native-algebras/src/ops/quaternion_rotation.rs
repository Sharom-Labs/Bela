//! Quaternion rotation matrices with live scalar arithmetic and point iteration.

use super::quaternion_wrappers11::{global, math_argument};
use crate::object::{attr, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};

pub static QUATERNION_TO_ROTATION_MATRIX: Op = Op::method(
    "Quaternion.to_rotation_matrix",
    "sympy.algebras.quaternion.Quaternion.to_rotation_matrix",
    "Quaternion",
    &[
        pos("self", Ty::Any),
        opt("v", Ty::Any, Lit::None),
        opt("homogeneous", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    rotation,
)
.borrow_objects();

pub fn binary(c: &Ctx<'_>, op: Arith, left: Value, right: Value) -> Result<Value> {
    raw_ops::binary(c, op, &math_argument(c, left)?, &math_argument(c, right)?)
}

pub fn rotation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let q = a.value(0);
    let norm = attr::call(c, &q, "norm", vec![])?;
    let exponent = Value::int(-2);
    let powered = if c.host.exports_containers() {
        c.host.binary_object("**", &norm, &exponent)?
    } else {
        slot::binary(c, "**", &norm, &exponent)?
    };
    let scale = match powered {
        Some(value) => value,
        None => {
            let norm = c.sympify_expr(&norm)?;
            let exponent = c.core.integer(-2);
            Value::Expr(if bela_core::parameters::evaluate() {
                c.core.pow(&norm, &exponent)?
            } else {
                c.core.pow_unevaluated(&norm, &exponent)?
            })
        }
    };
    let get = |name| attr::get(c, &q, name);
    let square = |name| raw_ops::square(c, &math_argument(c, get(name)?)?);
    let add = |left, right| binary(c, Arith::Add, left, right);
    let sub = |left, right| binary(c, Arith::Sub, left, right);
    let mul = |left, right| binary(c, Arith::Mul, left, right);
    let twice = || mul(Value::int(2), scale.clone());
    let (m00, m11, m22) = if c.truthy(&a.value(2))? {
        (
            mul(
                scale.clone(),
                sub(
                    sub(add(square("a")?, square("b")?)?, square("c")?)?,
                    square("d")?,
                )?,
            )?,
            mul(
                scale.clone(),
                sub(
                    add(sub(square("a")?, square("b")?)?, square("c")?)?,
                    square("d")?,
                )?,
            )?,
            mul(
                scale.clone(),
                add(
                    sub(sub(square("a")?, square("b")?)?, square("c")?)?,
                    square("d")?,
                )?,
            )?,
        )
    } else {
        (
            sub(
                Value::int(1),
                mul(twice()?, add(square("c")?, square("d")?)?)?,
            )?,
            sub(
                Value::int(1),
                mul(twice()?, add(square("b")?, square("d")?)?)?,
            )?,
            sub(
                Value::int(1),
                mul(twice()?, add(square("b")?, square("c")?)?)?,
            )?,
        )
    };
    let m01 = mul(
        twice()?,
        sub(mul(get("b")?, get("c")?)?, mul(get("d")?, get("a")?)?)?,
    )?;
    let m02 = mul(
        twice()?,
        add(mul(get("b")?, get("d")?)?, mul(get("c")?, get("a")?)?)?,
    )?;
    let m10 = mul(
        twice()?,
        add(mul(get("b")?, get("c")?)?, mul(get("d")?, get("a")?)?)?,
    )?;
    let m12 = mul(
        twice()?,
        sub(mul(get("c")?, get("d")?)?, mul(get("b")?, get("a")?)?)?,
    )?;
    let m20 = mul(
        twice()?,
        sub(mul(get("b")?, get("d")?)?, mul(get("c")?, get("a")?)?)?,
    )?;
    let m21 = mul(
        twice()?,
        add(mul(get("c")?, get("d")?)?, mul(get("b")?, get("a")?)?)?,
    )?;
    let mut rows = vec![
        vec![m00, m01, m02],
        vec![m10, m11, m12],
        vec![m20, m21, m22],
    ];
    let point = a.value(1);
    if c.truthy(&point)? {
        let coordinates = if let Some(items) = c.host.exact_unpack_items(&point)? {
            let count = items.len();
            if count != 3 {
                let message = if count < 3 {
                    format!("not enough values to unpack (expected 3, got {count})")
                } else {
                    format!("too many values to unpack (expected 3, got {count})")
                };
                return Err(bela_core::Error::InvalidArgument(message).into());
            }
            items
        } else {
            if !c.host.supports_iteration(&point)? && !c.host.iterable(&point)? {
                return Err(bela_core::Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    c.host.type_name(&point)
                ))
                .into());
            }
            let iterator = iter::of(c, &point)?;
            let mut items = Vec::new();
            for i in 0..3 {
                items.push(c.host.next_object(&iterator)?.ok_or_else(|| {
                    bela_core::Error::InvalidArgument(format!(
                        "not enough values to unpack (expected 3, got {i})"
                    ))
                })?);
            }
            if c.host.next_object(&iterator)?.is_some() {
                return Err(bela_core::Error::InvalidArgument(
                    "too many values to unpack (expected 3)".into(),
                )
                .into());
            }
            items
        };
        for (i, row) in rows.iter_mut().enumerate() {
            let translated = sub(
                sub(
                    sub(
                        coordinates[i].clone(),
                        mul(coordinates[0].clone(), row[0].clone())?,
                    )?,
                    mul(coordinates[1].clone(), row[1].clone())?,
                )?,
                mul(coordinates[2].clone(), row[2].clone())?,
            )?;
            row.push(translated);
        }
        rows.push(vec![
            Value::int(0),
            Value::int(0),
            Value::int(0),
            Value::int(1),
        ]);
    }
    let constructor = global(c, "Matrix", Value::None)?;
    if c.host.exports_containers() {
        return c.host.call_object(
            &constructor,
            vec![Value::List(rows.into_iter().map(Value::List).collect())],
        );
    }
    let n = rows.len();
    let data = rows
        .into_iter()
        .flatten()
        .map(|value| c.sympify_expr(&value))
        .collect::<Result<Vec<_>>>()?;
    Ok(crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot(
            "matrix.storage-read",
            bela_core::matrix_data::Matrix::new(n, n, data),
        ),
        &[Value::str("MutableDense")],
    ))
}

crate::register_ops! { QUATERNION_TO_ROTATION_MATRIX, }
