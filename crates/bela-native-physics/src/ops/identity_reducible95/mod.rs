//! Reducibility through live reversed indices and scalar-matrix predicates.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use std::sync::{Arc, Mutex};
const HOME: &str = "sympy.physics.quantum.identitysearch";
fn indices(c: &Ctx<'_>, begin: Value, end: Value) -> Result<Value> {
    // Capture reversed before range and before invoking either callable.
    let reverse = base::global_value(c, HOME, "reversed", Value::Builtin("_reverse95"))?;
    let range = base::global_value(c, HOME, "range", Value::Builtin("_range95"))?;
    if matches!(reverse, Value::Builtin("_reverse95"))
        && matches!(range, Value::Builtin("_range95"))
    {
        let start = c.host.index_integer(&begin)?.to_big();
        let mut next = c.host.index_integer(&end)?.to_big();
        return Ok(Value::Iter(Arc::new(Mutex::new(Box::new(move || {
            if next <= start {
                return Ok(None);
            }
            next -= 1;
            Ok(Some(Value::Int(next.clone().into())))
        })))));
    }
    let span = base::construct(c, &range, vec![begin, end], vec![])?;
    if matches!(reverse, Value::Builtin("_reverse95")) {
        return iter::reversed(c, &span);
    }
    iter::of(c, &base::construct(c, &reverse, vec![span], vec![])?)
}
fn is_reducible(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let circuit = a.value(0);
    let nqubits = a.value(1);
    let indices = indices(c, a.value(2), a.value(3))?;
    let mut current = Vec::new();
    while let Some(index) = c.host.next_object(&indices)? {
        let gate = slot::get_item(c, &circuit, &index)?;
        current.insert(0, gate);
        let predicate = base::global_value(
            c,
            HOME,
            "is_scalar_matrix",
            Value::Builtin("_scalar_matrix95"),
        )?;
        let result = if matches!(predicate, Value::Builtin("_scalar_matrix95")) {
            let n = c.index(&nqubits, "nqubits")?;
            if !(0..63).contains(&n) {
                return Err(bela_core::Error::InvalidArgument(
                    "number of qubits is outside the native matrix dimension range".into(),
                )
                .into());
            }
            let circuit = current
                .iter()
                .map(|gate| c.sympify_expr(gate))
                .collect::<Result<Vec<_>>>()?;
            Value::Bool(c.core.is_scalar_matrix(&circuit, n, false)?)
        } else {
            base::construct(
                c,
                &predicate,
                vec![
                    Value::Tuple(current.clone()),
                    nqubits.clone(),
                    Value::Bool(false),
                ],
                vec![],
            )?
        };
        if c.truthy(&result)? {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}
pub static IS_REDUCIBLE: Op = Op::function(
    "is_reducible",
    "sympy.physics.quantum.identitysearch.is_reducible",
    &[
        pos("circuit", Ty::Any),
        pos("nqubits", Ty::Any),
        pos("begin", Ty::Any),
        pos("end", Ty::Any),
    ],
    Ty::Any,
    is_reducible,
)
.borrow_objects();
crate::register_ops! { IS_REDUCIBLE }
