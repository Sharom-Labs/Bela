//! Random circuit composition using live length, range, draw and predicate services.
use crate::object::{base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use num_bigint::BigInt;
use std::sync::{Arc, Mutex};
#[allow(unused_imports)]
use bela_physics::prelude::*;
const HOME: &str = "sympy.physics.quantum.identitysearch";
fn random_identity_search(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let gates = a.value(0);
    let len = base::global_value(c, HOME, "len", Value::Builtin("_random_len96"))?;
    let size = if matches!(len, Value::Builtin("_random_len96")) {
        Value::Int(BigInt::from(slot::len(c, &gates)?).into())
    } else {
        base::construct(c, &len, vec![gates.clone()], vec![])?
    };
    let range = base::global_value(c, HOME, "range", Value::Builtin("_random_range96"))?;
    let iterator = if matches!(range, Value::Builtin("_random_range96")) {
        let end = c.host.index_integer(&a.value(1))?.to_big();
        let mut next = BigInt::from(0);
        Value::Iter(Arc::new(Mutex::new(Box::new(move || {
            if next >= end {
                return Ok(None);
            }
            let index = next.clone();
            next += 1;
            Ok(Some(Value::Int(index.into())))
        }))))
    } else {
        iter::of(c, &base::construct(c, &range, vec![a.value(1)], vec![])?)?
    };
    let mut circuit = Vec::new();
    while c.host.next_object(&iterator)?.is_some() {
        let randint = base::global_value(c, HOME, "randint", Value::Builtin("_random_int96"))?;
        let upper = crate::raw_ops::binary(c, crate::Arith::Sub, &size, &Value::int(1))?;
        let index = if matches!(randint, Value::Builtin("_random_int96")) {
            let upper = c.host.index_integer(&upper)?.to_big();
            if upper < BigInt::from(0) {
                let stop = &upper + 1;
                let message = match c.host.cpython_minor() {
                    11 => format!("empty range for randrange() (0, {stop}, {stop})"),
                    12 | 13 => format!("empty range in randrange(0, {stop})"),
                    _ => format!("empty range in randint(0, {upper})"),
                };
                return Err(bela_core::Error::InvalidArgument(message).into());
            }
            Value::Int(c.host.randrange(&(upper + 1))?.into())
        } else {
            base::construct(c, &randint, vec![Value::int(0), upper], vec![])?
        };
        circuit.push(slot::get_item(c, &gates, &index)?);
    }
    let predicate = base::global_value(
        c,
        HOME,
        "is_scalar_matrix",
        Value::Builtin("_random_scalar96"),
    )?;
    let is_scalar = if matches!(predicate, Value::Builtin("_random_scalar96")) {
        let n = c.index(&a.value(2), "nqubits")?;
        if !(0..63).contains(&n) {
            return Err(bela_core::Error::InvalidArgument(
                "number of qubits is outside the native matrix dimension range".into(),
            )
            .into());
        }
        let values = circuit
            .iter()
            .map(|gate| c.sympify_expr(gate))
            .collect::<Result<Vec<_>>>()?;
        c.core.is_scalar_matrix(&values, n, false)?
    } else {
        c.truthy(&base::construct(
            c,
            &predicate,
            vec![
                Value::Tuple(circuit.clone()),
                a.value(2),
                Value::Bool(false),
            ],
            vec![],
        )?)?
    };
    Ok(if is_scalar {
        Value::Tuple(circuit)
    } else {
        Value::None
    })
}
pub static RANDOM_IDENTITY_SEARCH: Op = Op::function(
    "random_identity_search",
    "sympy.physics.quantum.identitysearch.random_identity_search",
    &[
        pos("gate_list", Ty::Any),
        pos("numgates", Ty::Any),
        pos("nqubits", Ty::Any),
    ],
    Ty::Any,
    random_identity_search,
)
.borrow_objects();
crate::register_ops! { RANDOM_IDENTITY_SEARCH }
