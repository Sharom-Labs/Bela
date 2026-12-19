//! Unit unification and across-dimension policy over shared mapper views.
use super::slim_ph2_convert::{convert, dependencies, each, for_values, system};
use crate::object::{attr, base, compare, dict, list, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Node};
use bela_physics::{prelude::*, units::is_quantity};
fn simplify(c: &Ctx<'_>, expr: &Value, across: &Value, selected: &Value) -> Result<Value> {
    if c.truthy(&attr::get(c, expr, "is_Atom")?)? {
        return Ok(expr.clone());
    }
    let e = c.convert(expr)?;
    if !bela_core::traverse::post_order(std::slice::from_ref(&e))
        .iter()
        .any(|e| {
            is_quantity(e)
                || matches!(
                    e.node(),
                    Node::Compound(bela_physics::units::head::PREFIX, _)
                )
        })
    {
        return Ok(expr.clone());
    }
    let mut e = c.core.unit_replace_prefixes(&e)?;
    let cls = base::global_value(
        c,
        "sympy.physics.units",
        "Quantity",
        Value::Class("Quantity".into()),
    )?;
    let quantities = attr::call(c, &Value::Expr(e.clone()), "atoms", vec![cls])?;
    let groups = dict::new(dict::Flavor::Dict);
    for_values(c, &quantities, |q| {
        let dim = attr::get(c, &q, "dimension")?;
        if let Some(group) = dict::get_optional(c, &groups, &dim)? {
            attr::call(c, &group, "append", vec![q])?;
        } else {
            let group = if c.host.exports_containers() {
                c.host.list_value(&Value::List(vec![q]))?
            } else {
                Value::Shared(list::new(vec![q]).object())
            };
            dict::set_item(c, &groups, dim, group)?;
        }
        Ok(true)
    })?;
    for (_, group) in dict::items(c, &groups)? {
        if slot::len(c, &group)? == 1 {
            continue;
        }
        let ordered = base::call_global(c, "sympy", "ordered", vec![group], vec![], |c, args| {
            Ok(crate::ops::ordered::ordered(
                c,
                vec![
                    args[0].clone(),
                    Value::None,
                    Value::Bool(true),
                    Value::Bool(false),
                ],
            ))
        })?;
        let ordered = each(c, &ordered)?;
        let reference = c.core.div(
            &c.convert(&ordered[0])?,
            &c.convert(&attr::get(c, &ordered[0], "scale_factor")?)?,
        )?;
        let mut replacements = bela_core::hash::ExprMap::default();
        for q in &ordered[1..] {
            let value = c.core.mul([
                reference.clone(),
                c.convert(&attr::get(c, q, "scale_factor")?)?,
            ])?;
            replacements.insert(c.convert(q)?, value);
        }
        e = c.core.unit_replace_quantities(&e, &replacements)?;
    }
    if c.truthy(across)? {
        if selected.is_none() || c.host.same_object(selected, &Value::None) {
            return Err(Error::InvalidArgument(
                "unit_system must be specified if across_dimensions is True".into(),
            )
            .into());
        }
        let system = system(c, selected)?;
        let ds = attr::call(c, &system, "get_dimension_system", vec![])?;
        let dim = attr::call(
            c,
            &system,
            "get_dimensional_expr",
            vec![Value::Expr(e.clone())],
        )?;
        let deps = dependencies(c, dim, &ds)?;
        let all = attr::get(c, &ds, "dimensional_dependencies")?;
        let mut target = None;
        for_values(c, &attr::call(c, &all, "items", vec![])?, |pair| {
            let key = slot::get_item(c, &pair, &Value::int(0))?;
            let value = slot::get_item(c, &pair, &Value::int(1))?;
            if compare::equal(c, &value, &deps)? {
                let derived = attr::get(c, &system, "derived_units")?;
                let value = attr::call(c, &derived, "get", vec![key])?;
                if c.truthy(&value)? {
                    target = Some(value);
                }
                return Ok(false);
            }
            Ok(true)
        })?;
        if let Some(target) = target {
            return convert(c, &Value::Expr(e), &target, &system);
        }
    }
    Ok(Value::Expr(e))
}
pub static SIMPLIFY: Op = Op::function(
    "_units_simplify",
    "sympy_bela._runtime._units_simplify",
    &[
        pos("expr", Ty::Any),
        pos("across", Ty::Any),
        pos("system", Ty::Any),
    ],
    Ty::Any,
    |c, a| simplify(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
crate::register_ops! { SIMPLIFY, }
