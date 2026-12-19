//! Matrix-to-control conversion through the source helper and existing kernels.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.control.lti";
/// One step, without eagerly consuming a host row/cell generator.
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    match iterator {
        Value::Iter(f) => {
            (f.lock()
                .map_err(|_| bela_core::Error::Runtime("iterator poisoned".into()))?)()
        }
        _ => c.host.next_object(iterator),
    }
}
fn to_tfm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = a.value(0);
    let variable = a.value(1);
    let rows = attr::call(c, &matrix, "tolist", vec![])?;
    let rows = iter::of(c, &rows)?;
    let mut converted = Vec::new();
    while let Some(row) = next(c, &rows)? {
        let row = iter::of(c, &row)?;
        let mut cells = Vec::new();
        while let Some(expression) = next(c, &row)? {
            let class = base::global_value(
                c,
                HOME,
                "TransferFunction",
                Value::Builtin("_tf_rational36"),
            )?;
            let value = if matches!(class, Value::Builtin("_tf_rational36")) {
                Value::Expr(c.core.control_tf_from_rational(
                    &c.sympify_expr(&expression)?,
                    &c.sympify_expr(&variable)?,
                )?)
            } else {
                let function = attr::get(c, &class, "from_rational_expression")?;
                base::construct(c, &function, vec![expression, variable.clone()], vec![])?
            };
            cells.push(value);
        }
        converted.push(Value::List(cells));
    }
    let class = base::global_value(
        c,
        HOME,
        "TransferFunctionMatrix",
        Value::Builtin("_tfm_ctor36"),
    )?;
    if matches!(class, Value::Builtin("_tfm_ctor36")) {
        let rows = converted
            .iter()
            .map(|row| {
                let Value::List(cells) = row else {
                    unreachable!()
                };
                Ok(c.core.tuple(
                    &cells
                        .iter()
                        .map(|value| c.sympify_expr(value))
                        .collect::<Result<Vec<_>>>()?,
                )?)
            })
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.control_new(
            bela_physics::control::ControlClass::TransferFunctionMatrix,
            vec![c.core.tuple(&rows)?],
        )?));
    }
    base::construct(c, &class, vec![Value::List(converted)], vec![])
}
fn from_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, HOME, "_to_TFM", Value::Builtin("_tfm_from36"))?;
    let args = vec![a.value(1), a.value(2)];
    if matches!(function, Value::Builtin("_tfm_from36")) {
        return TO_TFM.run(c, &crate::bind::<String>(&TO_TFM, args, vec![])?);
    }
    base::construct(c, &function, args, vec![])
}
pub static TO_TFM: Op = Op::function(
    "_to_TFM",
    "sympy.physics.control.lti._to_TFM",
    &[pos("mat", Ty::Any), pos("var", Ty::Any)],
    Ty::Any,
    to_tfm,
)
.borrow_objects();
pub static FROM_MATRIX: Op = Op::method(
    "TransferFunctionMatrix.from_Matrix",
    "sympy.physics.control.lti.TransferFunctionMatrix.from_Matrix",
    "TransferFunctionMatrix",
    &[
        pos("cls", Ty::Any),
        pos("matrix", Ty::Any),
        pos("var", Ty::Any),
    ],
    Ty::Any,
    from_matrix,
)
.classmethod()
.borrow_objects();
crate::register_ops! {TO_TFM,FROM_MATRIX}
