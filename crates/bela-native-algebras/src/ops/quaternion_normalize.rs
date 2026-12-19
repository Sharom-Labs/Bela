//! Quaternion normalization through the live norm and multiplication protocol.
#[allow(unused_imports)]
use bela_algebras::prelude::*;

use super::quaternion_wrappers11::{global, math_argument};
use crate::object::{attr, base, class, instance, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_algebras::quaternion::Operand;
use bela_algebras::quaternion::Quaternion;

pub static QUATERNION_NORMALIZE: Op = Op::method(
    "Quaternion.normalize",
    "sympy.algebras.quaternion.Quaternion.normalize",
    "Quaternion",
    &[pos("self", Ty::Any)],
    Ty::Any,
    normalize,
)
.borrow_objects();

pub fn normalize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let norm = attr::call(c, &value, "norm", vec![])?;
    let reciprocal = c.host.div(c.core, &Value::int(1), &norm)?;
    let product = if c.host.exports_containers() {
        c.host.binary_object("*", &value, &reciprocal)?
    } else if let Some(state) = instance::of(&value) {
        if class::find_method(instance::spec(&state)?, "__mul__").is_some() {
            slot::binary(c, "*", &value, &reciprocal)?
        } else {
            None
        }
    } else {
        None
    };
    if let Some(result) = product {
        return Ok(result);
    }
    let norm = attr::get(c, &value, "_norm")?;
    let q = Quaternion {
        a: c.sympify_expr(&attr::get(c, &value, "a")?)?,
        b: c.sympify_expr(&attr::get(c, &value, "b")?)?,
        c: c.sympify_expr(&attr::get(c, &value, "c")?)?,
        d: c.sympify_expr(&attr::get(c, &value, "d")?)?,
        real_field: c.truthy(&attr::get(c, &value, "real_field")?)?,
        norm: if norm.is_none() {
            None
        } else {
            Some(c.sympify_expr(&norm)?)
        },
    };
    let scalar = c.sympify_expr(&reciprocal)?;
    match c
        .core
        .quaternion_mul(&Operand::Quat(q), &Operand::Scalar(scalar))?
    {
        Operand::Scalar(value) => Ok(Value::Expr(value)),
        Operand::Quat(q) => {
            let class = global(
                c,
                "Quaternion",
                Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
            )?;
            let args = [q.a, q.b, q.c, q.d]
                .into_iter()
                .map(Value::Expr)
                .map(|value| math_argument(c, value))
                .collect::<Result<Vec<_>>>()?;
            base::construct(
                c,
                &class,
                args,
                vec![
                    (
                        "norm".into(),
                        q.norm.map(Value::Expr).unwrap_or(Value::None),
                    ),
                    ("real_field".into(), Value::Bool(q.real_field)),
                ],
            )
        }
    }
}

crate::register_ops! { QUATERNION_NORMALIZE, }
