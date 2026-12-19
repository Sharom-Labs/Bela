//! Unit namespace search; metadata providers remain live, math is shared.
use super::slim_ph2_convert::system;
use crate::object::{attr, base, compare};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Node};
use bela_physics::{prelude::*, units::is_quantity};
fn dimension(c: &Ctx<'_>, value: &Value) -> bool {
    c.convert(value).is_ok_and(|e| {
        matches!(
            e.node(),
            Node::Compound(bela_physics::units::head::DIMENSION, _)
        )
    })
}
fn find(c: &Ctx<'_>, quantity: &Value, selected: &Value) -> Result<Vec<String>> {
    let system = system(c, selected)?;
    // Transport the module's real dir protocol, not a frozen alias table.
    let names = c.host.module_names("sympy.physics.units")?;
    let mut out = Vec::new();
    if let Some(query) = c.string_value(quantity) {
        for name in &names {
            if name.contains(&query) {
                let value = base::global_value(c, "sympy.physics.units", name, Value::None)?;
                if c.convert(&value).is_ok_and(|e| is_quantity(&e)) {
                    out.push(name.clone());
                }
            }
        }
        let missing =
            Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
        let value = base::global_value(c, "sympy.physics.units", &query, missing.clone()).map_err(
            |error| {
                if crate::error::exception_class(&error) == Some("AttributeError") {
                    Error::Attribute(format!(
                        "module 'sympy.physics.units' has no attribute '{query}'"
                    ))
                    .into()
                } else {
                    error
                }
            },
        )?;
        if c.host.same_object(&value, &missing) {
            return Err(Error::Attribute(format!(
                "module 'sympy.physics.units' has no attribute '{query}'"
            ))
            .into());
        }
        if dimension(c, &value) {
            out.extend(find(c, &value, &Value::str("SI"))?);
        }
    } else {
        let mut expected = None;
        for name in names {
            let other = base::global_value(c, "sympy.physics.units", &name, Value::None)?;
            if !c.convert(&other).is_ok_and(|e| is_quantity(&e)) {
                continue;
            }
            if expected.is_none() {
                expected = Some(if c.convert(quantity).is_ok_and(|e| is_quantity(&e)) {
                    attr::get(c, quantity, "dimension")?
                } else if dimension(c, quantity) {
                    quantity.clone()
                } else {
                    let expr =
                        attr::call(c, &system, "get_dimensional_expr", vec![quantity.clone()])?;
                    Value::Expr(c.core.unit_dimension(&c.convert(&expr)?, None)?)
                });
            }
            if compare::equal(
                c,
                &attr::get(c, &other, "dimension")?,
                expected.as_ref().unwrap(),
            )? {
                out.push(name);
            }
        }
    }
    out.sort();
    out.dedup();
    out.sort_by_key(|s| (s.chars().count(), s.clone()));
    Ok(out)
}
pub static FIND: Op = Op::function(
    "_units_find",
    "sympy_bela._runtime._units_find",
    &[pos("quantity", Ty::Any), pos("system", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            find(c, &a.value(0), &a.value(1))?
                .iter()
                .map(|s| Value::str(s))
                .collect(),
        ))
    },
)
.borrow_objects();
crate::register_ops! { FIND, }
