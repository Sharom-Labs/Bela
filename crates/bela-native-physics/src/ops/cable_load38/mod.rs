//! Cable load construction and tension queries through existing protocols.
use crate::object::{attr, base, compare, dict, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
const HOME: &str = "sympy.physics.continuum_mechanics.cable";
/// Resolve the source module's sympify binding on every source call.
fn sympify(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let function = base::global_value(c, HOME, "sympify", Value::Builtin("_cable_sympify38"))?;
    if matches!(function, Value::Builtin("_cable_sympify38")) {
        return c.sympify(&value);
    }
    base::construct(c, &function, vec![value], vec![])
}
/// Source `self._loads[kind]`, retaining the mapping and its own protocols.
fn loads(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    slot::get_item(c, &attr::get(c, this, "_loads")?, &Value::str(kind))
}
/// Source list allocation, owned before it is inserted into a mapping.
fn pair(a: Value, b: Value) -> Value {
    Value::Shared(list::new(vec![a, b]).object())
}
fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let order = a.value(1);
    let load = a.value(2);
    if compare::equal(c, &order, &Value::int(-1))? {
        if slot::len(c, &loads(c, &this, "distributed")?)? != 0 {
            return Err(Error::InvalidArgument("Distributed load already exists".into()).into());
        }
        let label = slot::get_item(c, &load, &Value::int(0))?;
        if slot::contains(c, &loads(c, &this, "point_load")?, &label)? {
            return Err(Error::InvalidArgument("Label already exists".into()).into());
        }
        let x = sympify(c, slot::get_item(c, &load, &Value::int(1))?)?;
        let y = sympify(c, slot::get_item(c, &load, &Value::int(2))?)?;
        let right = slot::get_item(c, &attr::get(c, &this, "_right_support")?, &Value::int(0))?;
        let beyond = c.host.compare(">", &x, &right)?;
        let outside = if beyond {
            true
        } else {
            let left = slot::get_item(c, &attr::get(c, &this, "_left_support")?, &Value::int(0))?;
            c.host.compare("<", &x, &left)?
        };
        if outside {
            return Err(Error::InvalidArgument(
                "The load should be positioned between the supports".into(),
            )
            .into());
        }
        let magnitude = sympify(c, slot::get_item(c, &load, &Value::int(3))?)?;
        let direction = sympify(c, slot::get_item(c, &load, &Value::int(4))?)?;
        slot::set_item(
            c,
            &loads(c, &this, "point_load")?,
            label.clone(),
            pair(magnitude, direction),
        )?;
        slot::set_item(
            c,
            &attr::get(c, &this, "_loads_position")?,
            label,
            pair(x, y),
        )?;
    } else if compare::equal(c, &order, &Value::int(0))? {
        if slot::len(c, &attr::get(c, &this, "_loads_position")?)? != 0 {
            return Err(Error::InvalidArgument("Point load(s) already exist".into()).into());
        }
        let label = slot::get_item(c, &load, &Value::int(0))?;
        if slot::contains(c, &loads(c, &this, "distributed")?, &label)? {
            return Err(Error::InvalidArgument("Label already exists".into()).into());
        }
        let magnitude = sympify(c, slot::get_item(c, &load, &Value::int(1))?)?;
        slot::set_item(c, &loads(c, &this, "distributed")?, label, magnitude)?;
    } else {
        return Err(Error::InvalidArgument("Order should be either -1 or 0".into()).into());
    }
    Ok(Value::None)
}
fn tension(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let x = a.value(1);
    let mapping = attr::get(c, &this, "_tension")?;
    let keys = attr::call(c, &mapping, "keys", vec![])?;
    if !slot::contains(c, &keys, &Value::str("distributed"))? {
        return Err(Error::InvalidArgument(
            "No distributed load added or solve method not called".into(),
        )
        .into());
    }
    let right = slot::get_item(c, &attr::get(c, &this, "_right_support")?, &Value::int(0))?;
    let beyond = c.host.compare(">", &x, &right)?;
    let outside = if beyond {
        true
    } else {
        let left = slot::get_item(c, &attr::get(c, &this, "_left_support")?, &Value::int(0))?;
        c.host.compare("<", &x, &left)?
    };
    if outside {
        return Err(Error::InvalidArgument(
            "The value of x should be between the two supports".into(),
        )
        .into());
    }
    let expression = slot::get_item(
        c,
        &attr::get(c, &this, "_tension")?,
        &Value::str("distributed"),
    )?;
    let symbol = base::global_value(c, HOME, "Symbol", Value::Builtin("_cable_symbol38"))?;
    let symbol = if matches!(symbol, Value::Builtin("_cable_symbol38")) {
        Value::Expr(c.core.symbol("X"))
    } else {
        base::construct(c, &symbol, vec![Value::str("X")], vec![])?
    };
    let method = attr::get(c, &expression, "subs")?;
    let lowest = attr::get(c, &this, "_lowest_x_global")?;
    let position = raw_ops::binary(c, Arith::Sub, &x, &lowest)?;
    let replacements = dict::new(dict::Flavor::Dict);
    dict::set_item(c, &replacements, symbol, position)?;
    base::construct(
        c,
        &method,
        vec![Value::Shared(replacements.object())],
        vec![],
    )
}
pub static APPLY: Op = Op::method(
    "Cable.apply_load",
    "sympy.physics.continuum_mechanics.cable.Cable.apply_load",
    "Cable",
    &[
        pos("self", Ty::Any),
        pos("order", Ty::Any),
        pos("load", Ty::Any),
    ],
    Ty::Any,
    apply,
)
.borrow_objects();
pub static TENSION: Op = Op::method(
    "Cable.tension_at",
    "sympy.physics.continuum_mechanics.cable.Cable.tension_at",
    "Cable",
    &[pos("self", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    tension,
)
.borrow_objects();
crate::register_ops! {APPLY,TENSION}
