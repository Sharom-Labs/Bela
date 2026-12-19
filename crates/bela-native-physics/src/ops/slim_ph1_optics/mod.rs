//! Optics constructor/property transport over the existing physics engine.
//! Public formula ops (including deviation) remain their single implementation.
use super::slim_ph1_protocol::*;
use crate::object::{attr, slot};
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
use bela_core::Expr;
use bela_core::matrix_data::Matrix;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_physics::optics::{RayTransferKind, Vacuum};
#[allow(unused_imports)]
use bela_physics::prelude::*;

pub static OPTICS: Op = Op::function(
    "_slim_ph1_optics",
    "sympy_bela._runtime._slim_ph1_optics",
    &[
        pos("name", Ty::Any),
        pos("args", Ty::Any),
        opt("kwargs", Ty::Any, Lit::None),
    ],
    Ty::Any,
    run,
)
.borrow_objects();
pub static MATRIX_ARGS: Op = Op::function(
    "_slim_ph1_optics_matrix_args",
    "sympy_bela._runtime._slim_ph1_optics_matrix_args",
    &[pos("kind", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    matrix_args,
)
.borrow_objects();
crate::register_ops! {OPTICS,MATRIX_ARGS}
fn mutable(c: &Ctx<'_>, v: &Value) -> bool {
    matrix_owner::get(&(v)).is_some()
        || (attr::has(c, v, "_rs").unwrap_or(false)
            && c.host.native_expression(v).ok().flatten().is_none())
}
fn mutable_matrix(c: &Ctx<'_>, v: &Value) -> Result<Matrix> {
    if let Some(m) = matrix_owner::get(&(v)) {
        return Ok(m.0.clone());
    }
    let data = attr::call(c, v, "_rs", vec![])?;
    let rows = c
        .host
        .index_integer(&slot::get_item(c, &data, &Value::int(0))?)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("matrix size overflow".into()))?;
    let cols = c
        .host
        .index_integer(&slot::get_item(c, &data, &Value::int(1))?)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("matrix size overflow".into()))?;
    let flat = list(c, &slot::get_item(c, &data, &Value::int(2))?)?
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Matrix::new(
        usize::try_from(rows)
            .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?,
        usize::try_from(cols)
            .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?,
        flat,
    ))
}
fn matrix_args(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kind = text(c, &a.value(0))?;
    let values = a.value(1);
    let args = list(c, &values)?;
    let (count, shape, what) = if kind == "RayTransferMatrix" {
        (
            4,
            (2, 2),
            "Expecting 2x2 Matrix or the 4 elements of\n                the Matrix",
        )
    } else {
        (
            2,
            (2, 1),
            "Expecting 2x1 Matrix or the 2 elements of\n                the Matrix",
        )
    };
    if args.len() == 1 && mutable(c, &args[0]) {
        let valid = if let Some(m) = matrix_owner::get(&args[0]) {
            (m.0.rows, m.0.cols) == shape
        } else {
            let sh = attr::get(c, &args[0], "shape")?;
            let sh = list(c, &sh)?;
            sh.len() == 2
                && c.host.eq(&sh[0], &Value::int(shape.0 as i64))?
                && c.host.eq(&sh[1], &Value::int(shape.1 as i64))?
        };
        if valid {
            return Ok(args[0].clone());
        }
    }
    if args.len() == count {
        return Ok(Value::Tuple(if count == 4 {
            vec![
                Value::Tuple(args[..2].to_vec()),
                Value::Tuple(args[2..].to_vec()),
            ]
        } else {
            args.into_iter().map(|v| Value::Tuple(vec![v])).collect()
        }));
    }
    Err(Error::InvalidArgument(dedent(
        c,
        &format!(
            "\n                {what} but got {}",
            c.host.to_str(&values)?
        ),
    )?)
    .into())
}
fn optional(c: &Ctx<'_>, v: &Value, strictly: bool) -> Result<Option<Expr>> {
    if none(c, v) {
        Ok(None)
    } else {
        Ok(Some(if strictly { sym(c, v)? } else { expr(c, v)? }))
    }
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = text(c, &a.value(0))?;
    let args = list(c, &a.value(1))?;
    let at = |i: usize| -> Result<&Value> {
        args.get(i)
            .ok_or_else(|| Error::Index("tuple index out of range".into()).into())
    };
    let e = |i| expr(c, at(i)?);
    let node_args = |i| -> Result<Vec<Expr>> { Ok(c.convert(at(i)?)?.args().to_vec()) };
    if let Some(kind) = RayTransferKind::from_name(&name) {
        return Ok(expressions(c.core.optics_ray_transfer(
            kind,
            &(0..kind.arity()).map(&e).collect::<Result<Vec<_>>>()?,
        )?));
    }
    let result = match name.as_str() {
        "beam" => {
            return Ok(expressions(c.core.optics_beam_args(
                &e(0)?,
                &e(1)?,
                optional(c, at(2)?, false)?.as_ref(),
                optional(c, at(3)?, false)?.as_ref(),
                &e(4)?,
            )?));
        }
        "beam_transform" => {
            return Ok(expressions(c.core.optics_beam_transform(
                &mutable_matrix(c, at(0)?)?.data,
                &node_args(1)?,
            )?));
        }
        n if n.starts_with("beam.") => c.core.optics_beam_property(&n[5..], &node_args(0)?),
        "medium" => {
            let vacuum = (e(3)?, e(4)?, e(5)?);
            let vacuum = Vacuum {
                c: &vacuum.0,
                e0: &vacuum.1,
                u0: &vacuum.2,
            };
            let (pp, v) = c.core.optics_medium_new(
                optional(c, at(0)?, true)?.as_ref(),
                optional(c, at(1)?, true)?.as_ref(),
                optional(c, at(2)?, true)?.as_ref(),
                &vacuum,
            )?;
            return Ok(Value::Tuple(vec![Value::Bool(pp), expressions(v)]));
        }
        "medium.property" => {
            let prop = text(c, at(0)?)?;
            let medium = c.convert(at(1)?)?;
            let pp = c.host.truthy(at(2)?)?;
            return c
                .core
                .optics_medium_property(&prop, pp, &medium.args()[1..], &e(3)?)?
                .map(Value::Expr)
                .ok_or_else(|| Error::Attribute(prop).into());
        }
        "twave" => {
            return Ok(expressions(c.core.optics_twave_args(
                &sym(c, at(0)?)?,
                optional(c, at(1)?, true)?.as_ref(),
                &sym(c, at(2)?)?,
                optional(c, at(3)?, true)?.as_ref(),
                &e(4)?,
            )?));
        }
        "twave.add" => {
            return Ok(expressions(c.core.optics_twave_add(
                &node_args(0)?,
                &node_args(1)?,
                &e(2)?,
            )?));
        }
        "twave.scale" => {
            let other = c.sympify(at(1)?)?;
            return c
                .core
                .optics_twave_scale(&node_args(0)?, &c.convert(&other)?)?
                .map(expressions)
                .ok_or_else(|| {
                    Error::Type(format!(
                        "{} and TWave objects cannot be multiplied.",
                        c.host.type_name(&other)
                    ))
                    .into()
                });
        }
        "twave.rewrite" => c
            .core
            .optics_twave_rewrite(&text(c, at(0)?)?, &node_args(1)?, &e(2)?),
        n if n.starts_with("twave.") => {
            c.core
                .optics_twave_property(&n[6..], &node_args(0)?, &e(1)?)
        }
        // The legacy duplicate branch is replaced by the existing shared op.
        "deviation" => return table(c, "deviation", args, vec![]),
        _ => return Err(Error::InvalidArgument(name).into()),
    }?;
    Ok(Value::Expr(result))
}
