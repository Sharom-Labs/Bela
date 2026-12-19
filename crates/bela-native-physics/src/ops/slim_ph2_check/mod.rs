//! Dimensional consistency policy, including source callback/cleanup order.
use super::slim_ph2_convert::{each, for_items, for_values, system};
use crate::object::{attr, base, compare, dict, set, slot, sort};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr, Node};
use bela_physics::{prelude::*, units::is_quantity};
fn has(e: &Expr, dimension: bool) -> bool {
    bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|e| {
            if dimension {
                matches!(
                    e.node(),
                    Node::Compound(bela_physics::units::head::DIMENSION, _)
                )
            } else {
                is_quantity(e)
            }
        })
}
fn atoms(c: &Ctx<'_>, value: &Value, kind: &str) -> Result<Value> {
    let cls = base::global_value(c, "sympy", kind, Value::Class(kind.into()))?;
    attr::call(c, value, "atoms", vec![cls])
}
fn check(c: &Ctx<'_>, expr: &Value, selected: &Value) -> Result<Value> {
    let system = system(c, selected)?;
    let ds = attr::call(c, &system, "get_dimension_system", vec![])?;
    for_values(c, &atoms(c, expr, "Add")?, |add| {
        let deset = set::new(c, set::Flavor::Set)?;
        for_values(c, &attr::get(c, &add, "args")?, |ai| {
            if c.truthy(&attr::get(c, &ai, "is_number")?)? {
                set::add(c, &deset, Value::Tuple(vec![]))?;
                return Ok(true);
            }
            let e = c.convert(&ai)?;
            let args = if matches!(e.node(), Node::Mul(_)) {
                bela_core::order::sympy_args(&e)
            } else {
                vec![e]
            };
            let mut skip = false;
            let dims = dict::new(dict::Flavor::Dict);
            for mut i in args {
                if has(&i, false) {
                    let value =
                        attr::call(c, &system, "get_dimensional_expr", vec![Value::Expr(i)])?;
                    i = c.core.unit_dimension(&c.convert(&value)?, None)?;
                }
                if has(&i, true) {
                    let dep =
                        attr::call(c, &ds, "get_dimensional_dependencies", vec![Value::Expr(i)])?;
                    for_items(c, &dep, |key, value| {
                        let value = if let Some(old) = dict::get_optional(c, &dims, &key)? {
                            Value::Expr(c.core.add([c.convert(&value)?, c.convert(&old)?])?)
                        } else {
                            value
                        };
                        if compare::equal(c, &value, &Value::int(0))? {
                            if dict::contains(c, &dims, &key)? {
                                slot::del_item(c, &Value::Shared(dims.object()), &key)?;
                            }
                        } else {
                            dict::set_item(c, &dims, key, value)?;
                        }
                        Ok(true)
                    })?;
                } else if !c.core.free_symbols(&i).is_empty() {
                    skip = true;
                    break;
                }
            }
            if !skip {
                let entries = Value::List(
                    dict::items(c, &dims)?
                        .into_iter()
                        .map(|(k, v)| Value::Tuple(vec![k, v]))
                        .collect(),
                );
                let key = base::global_value(
                    c,
                    "sympy",
                    "default_sort_key",
                    Value::Builtin("default_sort_key"),
                )?;
                let sorted = sort::sorted(c, &entries, Some(key), None)?;
                set::add(c, &deset, Value::Tuple(each(c, &sorted)?))?;
                if slot::len(c, &Value::Shared(deset.object()))? > 1 {
                    return Err(Error::InvalidArgument(format!(
                        "addends have incompatible dimensions: {}",
                        c.host.to_str(&Value::Shared(deset.object()))?
                    ))
                    .into());
                }
            }
            Ok(true)
        })?;
        Ok(true)
    })?;
    let mut replacements = bela_core::hash::ExprMap::default();
    for_values(c, &atoms(c, expr, "Mul")?, |m| {
        let e = c.convert(&m)?;
        if e.args().iter().any(|i| {
            matches!(
                i.node(),
                Node::Compound(bela_physics::units::head::DIMENSION, _)
            )
        }) {
            let mut args = Vec::new();
            for i in bela_core::order::sympy_args(&e) {
                if !c.truthy(&attr::get(c, &Value::Expr(i.clone()), "is_number")?)? {
                    args.push(i);
                }
            }
            replacements.insert(e, c.core.mul(args)?);
        }
        Ok(true)
    })?;
    Ok(Value::Expr(c.core.unit_replace_quantities(
        &c.convert(expr)?,
        &replacements,
    )?))
}
pub static CHECK: Op = Op::function(
    "_units_check",
    "sympy_bela._runtime._units_check",
    &[pos("expr", Ty::Any), pos("system", Ty::Any)],
    Ty::Any,
    |c, a| check(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
crate::register_ops! { CHECK, }
