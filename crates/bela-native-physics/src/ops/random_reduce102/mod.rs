//! Ordered random reductions using actual gate-identity owners.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use super::random_insert99::{Draw, length};
use crate::object::{attr, base, iter, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.quantum.circuitutils";
fn flatten(c: &Ctx<'_>, identities: Value) -> Result<Value> {
    let function =
        base::global_value(c, HOME, "flatten_ids", Value::Builtin("_reduce_flatten102"))?;
    if !matches!(function, Value::Builtin("_reduce_flatten102")) {
        return base::construct(c, &function, vec![identities], vec![]);
    }
    let mut values = Vec::new();
    let iterator = iter::of(c, &identities)?;
    while let Some(value) = c.host.next_object(&iterator)? {
        let equivalent = equivalents(c, &value)?;
        values.extend(sorted(c, iter::items(c, &equivalent)?)?);
    }
    Ok(Value::List(sorted(c, values)?))
}
pub fn equivalents(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(expr) = c.host.basic_expr(value)?
        && bela_physics::quantum::is(
            &expr,
            bela_physics::quantum::QRole::GateIdentity,
        )
    {
        let circuits = c
            .core
            .generate_equivalent_ids(
                &bela_physics::quantum::gate::identitysearch::Seq::Gates(
                    expr.args().to_vec(),
                ),
            )?
            .unwrap_or_default();
        return Ok(Value::Set(
            circuits
                .into_iter()
                .map(|circuit| Value::Tuple(circuit.into_iter().map(Value::Expr).collect()))
                .collect(),
        ));
    }
    attr::get(c, value, "equivalent_ids")
}
fn sorted(c: &Ctx<'_>, values: Vec<Value>) -> Result<Vec<Value>> {
    let mut keyed = Vec::new();
    let function = base::global_value(
        c,
        HOME,
        "default_sort_key",
        Value::Builtin("_reduce_sortkey102"),
    )?;
    for (index, value) in values.into_iter().enumerate() {
        let key = if matches!(function, Value::Builtin("_reduce_sortkey102")) {
            let op = &super::default_sort_key::DEFAULT_SORT_KEY;
            op.run(
                c,
                &crate::bind(op, vec![value.clone()], Vec::<(String, Value)>::new())?,
            )?
        } else {
            base::construct(c, &function, vec![value.clone()], vec![])?
        };
        keyed.push(Value::Tuple(vec![key, Value::int(index as i64), value]));
    }
    let decorated = Value::Shared(list::new(keyed).object());
    attr::call(c, &decorated, "sort", vec![])?;
    iter::items(c, &decorated)?
        .into_iter()
        .map(|item| slot::get_item(c, &item, &Value::int(2)))
        .collect()
}
fn helper(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let function = base::global_value(c, HOME, name, Value::Builtin(name))?;
    if matches!(&function, Value::Builtin(value) if *value == name) {
        let op = crate::ops::find(name).expect("registered circuit primitive");
        op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
    } else {
        base::construct(c, &function, args, vec![])
    }
}
fn pop(c: &Ctx<'_>, ids: &mut Value, index: Value) -> Result<Value> {
    if let Value::List(values) = ids {
        let mut index = c.host.index_integer(&index)?.to_i64().ok_or_else(|| {
            bela_core::Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
        if index < 0 {
            index += values.len() as i64;
        }
        if index < 0 || index as usize >= values.len() {
            return Err(bela_core::Error::Index("pop index out of range".into()).into());
        }
        Ok(values.remove(index as usize))
    } else {
        attr::call(c, ids, "pop", vec![index])
    }
}
fn random_reduce(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let factory = base::global_value(
        c,
        "sympy.core.random",
        "_randrange",
        Value::Builtin("_insert_rng99"),
    )?;
    let mut circuit = a.value(0);
    let identities = a.value(1);
    if !c.truthy(&identities)? {
        return Ok(circuit);
    }
    let check = base::global_value(
        c,
        HOME,
        "isinstance",
        Value::Builtin("_reduce_isinstance102"),
    )?;
    let mul = base::global_value(c, HOME, "Mul", Value::Class("Mul".into()))?;
    let is_mul = if matches!(check, Value::Builtin("_reduce_isinstance102")) {
        c.host
            .basic_expr(&circuit)?
            .is_some_and(|e| matches!(e.node(), bela_core::Node::Mul(_)))
    } else {
        c.truthy(&base::construct(
            c,
            &check,
            vec![circuit.clone(), mul],
            vec![],
        )?)?
    };
    if is_mul {
        circuit = attr::get(c, &circuit, "args")?;
    }
    let mut ids = flatten(c, identities)?;
    let mut draw = Draw::new(c, factory, a.value(2))?;
    while c.truthy(&ids)? {
        let index = draw.call(c, length(c, ids.clone())?)?;
        let identity = pop(c, &mut ids, index)?;
        let position = helper(
            c,
            "find_subcircuit",
            vec![circuit.clone(), identity.clone()],
        )?;
        if c.truthy(&c.host.rich_compare("!=", &position, &Value::int(-1))?)? {
            return helper(c, "replace_subcircuit", vec![circuit, identity]);
        }
    }
    Ok(circuit)
}
pub static RANDOM_REDUCE: Op = Op::function(
    "random_reduce",
    "sympy.physics.quantum.circuitutils.random_reduce",
    &[
        pos("circuit", Ty::Any),
        pos("gate_ids", Ty::Any),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    random_reduce,
)
.borrow_objects();
crate::register_ops! { RANDOM_REDUCE }
