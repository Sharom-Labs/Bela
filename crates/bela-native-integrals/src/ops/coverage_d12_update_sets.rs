//! Risch atom selection over live set and predicate protocols.
use crate::object::{attr, base, generator, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.integrals.risch";
pub static UPDATE_SETS: Op = Op::function(
    "update_sets",
    "sympy.integrals.risch.update_sets",
    &[
        pos("seq", Ty::Any),
        pos("atoms", Ty::Any),
        pos("func", Ty::Any),
    ],
    Ty::Any,
    update_sets,
)
.borrow_objects();
crate::register_ops! { UPDATE_SETS, }

fn list(c: &Ctx<'_>, function: &Value, value: Value) -> Result<Value> {
    if matches!(function, Value::Builtin("list")) {
        c.host.list_value(&value)
    } else {
        base::construct(c, function, vec![value], vec![])
    }
}

// A native filter is a builtin iterator, not a generator: callback errors do
// not finish it, and StopIteration from the predicate ends only that next().
fn filter(c: &Ctx<'_>, predicate: Value, values: Value) -> Result<Value> {
    let iterator = iter::of(c, &values)?;
    Ok(generator::builtin(
        "filter",
        Box::new(move || {
            crate::iter_ctx(|c| {
                let next = || -> Result<Option<Value>> {
                    while let Some(value) = c.host.next_slot_object(&iterator)? {
                        let answer = if matches!(predicate, Value::None) {
                            value.clone()
                        } else {
                            base::construct(c, &predicate, vec![value.clone()], vec![])?
                        };
                        if c.truthy(&answer)? {
                            return Ok(Some(value));
                        }
                    }
                    Ok(None)
                };
                match next() {
                    Err(error) if c.host.is_stop_iteration(&error) => Ok(None),
                    result => result,
                }
            })
        }),
    ))
}

fn update_sets(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = base::global_value(c, MODULE, "set", Value::Builtin("set"))?;
    let selected = if matches!(constructor, Value::Builtin("set")) {
        Value::Shared(set::from_iterable(c, set::Flavor::Set, &a.value(0))?.object())
    } else {
        base::construct(c, &constructor, vec![a.value(0)], vec![])?
    };
    // Wire set values are immutable snapshots of actual language sets.
    // Give them their canonical owned set protocol before method lookup.
    let atoms = match a.value(1) {
        value @ (Value::Set(_) | Value::FrozenSet(_)) => {
            crate::object::copy::adopt_snapshot(c, value)?
        }
        value => value,
    };
    let selected = attr::call(c, &atoms, "intersection", vec![selected])?;
    // General object slots, then the owned set's builtin numeric descriptor.
    // The scalar arithmetic reader deliberately does not own set operators.
    let new = if let Some(value) = c.host.binary_object("-", &atoms, &selected)? {
        value
    } else if let Some(value) =
        crate::object::builtins::call(c, &atoms, "__sub__", &[selected.clone()])?
        && !matches!(value, Value::NotImplemented)
    {
        value
    } else {
        crate::raw_ops::binary(c, crate::Arith::Sub, &atoms, &selected)?
    };
    let update_arguments = || {
        let list_function = base::global_value(c, MODULE, "list", Value::Builtin("list"))?;
        let filter_function = base::global_value(c, MODULE, "filter", Value::Builtin("filter"))?;
        let filtered = if matches!(filter_function, Value::Builtin("filter")) {
            filter(c, a.value(2), new)?
        } else {
            base::construct(c, &filter_function, vec![a.value(2), new], vec![])?
        };
        Ok(vec![list(c, &list_function, filtered)?])
    };
    let exact_mutable_set = if let Some(state) = set::of(&selected) {
        set::flavor(&state)? == set::Flavor::Set
    } else {
        false
    };
    if !c.host.exports_containers() && exact_mutable_set {
        // An exact native set's builtin update descriptor cannot be rebound.
        attr::call(c, &selected, "update", update_arguments()?)?;
    } else {
        attr::call_lazy(c, &selected, "update", update_arguments)?;
    }
    let list_function = base::global_value(c, MODULE, "list", Value::Builtin("list"))?;
    list(c, &list_function, selected)
}
