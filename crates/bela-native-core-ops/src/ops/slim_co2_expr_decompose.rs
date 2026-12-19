//! Coefficient grouping, including source method overrides and encounter order.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::{attr, dict};
use crate::op::{Ty, pos, varargs};
use crate::{Ctx, Op, Result, Value};
use bela_core::Error;
crate::register_ops! { COEFFICIENTS, }
pub static COEFFICIENTS: Op = Op::function(
    "Expr.as_coefficients_dict",
    "sympy_bela._runtime.co2.core.expr.Expr.as_coefficients_dict",
    &[pos("self", Ty::Any), varargs("syms", Ty::Any)],
    Ty::Any,
    |c, a| {
        // Retained values must be compared to the runtime singleton objects,
        // not to an Expr transported through the other side of the codec.
        let (one, zero) = if c.host.exports_containers() {
            let singletons = c.host.module_value("sympy", "S", Value::None)?;
            (
                attr::get(c, &singletons, "One")?,
                attr::get(c, &singletons, "Zero")?,
            )
        } else {
            (Value::Expr(c.core.int(1)), Value::Expr(c.core.int(0)))
        };
        let grouped = dict::new(dict::Flavor::Dict);
        let out = dict::new_default(Value::Builtin("int"));
        let push = |key: Value, value: Value| -> Result<()> {
            let values = dict::get(c, &grouped, &key, Value::None)?;
            let mut bucket = if nil(c, &values) {
                vec![]
            } else {
                items(c, &values)?
            };
            bucket.push(value);
            // A runtime dict codec can materialize its list value. Replace the
            // private bucket rather than assuming its exported view is native.
            dict::set_item(
                c,
                &grouped,
                key,
                Value::Shared(crate::object::list::new(bucket).object()),
            )?;
            Ok(())
        };
        if a.varargs.is_empty() {
            for term in terms(c, &a.value(0))? {
                let (coefficient, monomial) =
                    pair(c, &attr::call(c, &term, "as_coeff_Mul", vec![])?)?;
                push(monomial, coefficient)?;
            }
            for (key, values) in dict::items(c, &grouped)? {
                let values = items(c, &values)?;
                let value = if values.len() == 1 {
                    values[0].clone()
                } else {
                    add(c, values)?
                };
                dict::set_item(c, &out, key, value)?;
            }
            return Ok(Value::Shared(out.object()));
        }
        let (independent, dependent) = pair(
            c,
            &attr::call_kw(
                c,
                &a.value(0),
                "as_independent",
                a.varargs.clone(),
                vec![("as_Add".into(), Value::Bool(true))],
            )?,
        )?;
        let mul = c
            .host
            .module_value("sympy.core.mul", "Mul", Value::Class("Mul".into()))?;
        for term in terms(c, &dependent)? {
            if c.host.instance_of(&term, &mul)? {
                let (coefficient, factors) =
                    pair(c, &attr::call(c, &term, "as_coeff_mul", a.varargs.clone())?)?;
                if c.host.same_object(&coefficient, &one) {
                    push(term, coefficient)?;
                } else {
                    let monomial = if c.host.exports_containers() {
                        attr::call(c, &term, "_new_rawargs", items(c, &factors)?)?
                    } else {
                        super::slim_co2_operations::from_args(
                            c,
                            &attr::get(c, &term, "func")?,
                            &factors,
                        )?
                    };
                    push(monomial, coefficient)?;
                }
            } else if c.truthy(&term)? {
                push(term, one.clone())?;
            }
        }
        for (key, values) in dict::items(c, &grouped)? {
            dict::set_item(c, &out, key, add(c, items(c, &values)?)?)?;
        }
        if !c.host.same_object(&independent, &zero) {
            dict::set_item(c, &out, one, independent)?;
        }
        Ok(Value::Shared(out.object()))
    },
)
.borrow_objects();
fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let values = items(c, value)?;
    if values.len() != 2 {
        return Err(Error::InvalidArgument(format!(
            "expected tuple of length 2, but got tuple of length {}",
            values.len()
        ))
        .into());
    }
    Ok((values[0].clone(), values[1].clone()))
}
fn terms(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let add = c
        .host
        .module_value("sympy.core.add", "Add", Value::Class("Add".into()))?;
    if c.host.instance_of(value, &add)? {
        items(c, &attr::get(c, value, "args")?)
    } else {
        Ok(vec![value.clone()])
    }
}
fn add(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let class = c
            .host
            .module_value("sympy.core.add", "Add", Value::Class("Add".into()))?;
        return c.host.call_object(&class, values);
    }
    let values = values
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.add(values)?))
}
