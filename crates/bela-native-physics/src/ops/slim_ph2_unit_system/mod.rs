//! PH2 spike: the last active legacy UnitSystem policy, over the existing
//! engine-owned UnitSystem/DimensionSystem records and ordinary view protocols.
use crate::object::{attr, iter};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_physics::prelude::*;

fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let values = c.host.tuple_items(value)?;
    if values.len() != 2 {
        return Err(Error::Type(format!(
            "expected tuple of length 2, but got tuple of length {}",
            values.len()
        ))
        .into());
    }
    Ok((values[0].clone(), values[1].clone()))
}
fn entries<T>(
    c: &Ctx<'_>,
    system: &Value,
    name: &str,
    mut decode: impl FnMut(Value, Value) -> Result<T>,
) -> Result<Vec<T>> {
    let mapping = attr::get(c, system, name)?;
    let items = attr::call(c, &mapping, "items", vec![])?;
    let cursor = iter::of(c, &items)?;
    let mut result = Vec::new();
    loop {
        let item = match &cursor {
            Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&cursor)?,
        };
        let Some(item) = item else {
            return Ok(result);
        };
        let (key, value) = pair(c, &item)?;
        result.push(decode(key, value)?);
    }
}
fn validate(c: &Ctx<'_>, system: &Value) -> Result<Value> {
    // Keep source evaluation order and streaming decode. All host activity
    // occurs outside record/container guards, including the engine callback.
    let factors = entries(c, system, "_quantity_scale_factors", |key, value| {
        Ok((c.convert(&key)?, c.sympify_expr(&value)?))
    })?;
    let dimensions = entries(c, system, "_quantity_dimension_map", |key, value| {
        let key = c.convert(&key)?;
        let dimension = if value.is_none() || c.host.same_object(&value, &Value::None) {
            None
        } else {
            Some(c.sympify_expr(&value)?)
        };
        Ok((key, dimension))
    })?;
    let dimensions_node = c.convert(&attr::call(c, system, "get_dimension_system", vec![])?)?;
    let mut pending = None;
    let mut dimensional = |expression: &Expr| {
        let result = (|| -> Result<Expr> {
            let value = attr::call(
                c,
                system,
                "get_dimensional_expr",
                vec![Value::Expr(expression.clone())],
            )?;
            c.sympify_expr(&value)
        })();
        result.map_err(|error| {
            pending = Some(error);
            Error::Unsupported("dimensional expression callback".into())
        })
    };
    let result = c.core.unit_validate_scale_factors(
        &dimensions_node,
        &factors,
        &dimensions,
        &mut dimensional,
    );
    if let Some(error) = pending {
        return Err(error);
    }
    Ok(Value::Expr(result?))
}

pub static VALIDATE: Op = Op::function(
    "_slim_ph2_units_validate_scale_factors",
    "sympy_bela._runtime._slim_ph2_units_validate_scale_factors",
    &[pos("system", Ty::Any)],
    Ty::Any,
    |c, a| validate(c, &a.value(0)),
)
.borrow_objects();
crate::register_ops! { VALIDATE, }
