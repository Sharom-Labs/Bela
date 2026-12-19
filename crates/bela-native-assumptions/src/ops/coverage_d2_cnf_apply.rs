//! CNF application and NNF distribution, preserving source lookup/iteration order.
use crate::object::class::ClassSpec;
use crate::object::{attr, base, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.assumptions.cnf";

pub static CNF_RCALL: Op = Op::method(
    "CNF.rcall",
    "sympy.assumptions.cnf.CNF.rcall",
    "CNF",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    cnf_rcall,
)
.borrow_objects();

pub static DISTRIBUTE_AND_OVER_OR: Op = Op::function(
    "distribute_AND_over_OR",
    "sympy.assumptions.cnf.distribute_AND_over_OR",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    distribute_and_over_or,
)
.borrow_objects();

crate::register_ops! { CNF_RCALL, DISTRIBUTE_AND_OVER_OR, }

fn global_class(c: &Ctx<'_>, spec: &'static ClassSpec) -> Result<Value> {
    base::global_value(c, MODULE, spec.name, Value::ClassIdentity(spec.identity()))
}

fn construct(c: &Ctx<'_>, spec: &'static ClassSpec, args: Vec<Value>) -> Result<Value> {
    base::construct(c, &global_class(c, spec)?, args, vec![])
}

/// A comprehension advances its iterator only after the preceding callback.
fn map(
    c: &Ctx<'_>,
    source: &Value,
    mut f: impl FnMut(Value) -> Result<Value>,
) -> Result<Vec<Value>> {
    let iterator = iter::of(c, source)?;
    let mut values = Vec::new();
    loop {
        let next = match &iterator {
            Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&iterator)?,
        };
        match next {
            Some(value) => values.push(f(value)?),
            None => return Ok(values),
        }
    }
}

fn cnf_rcall(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let clauses = attr::get(c, &a.value(0), "clauses")?;
    let clauses = map(c, &clauses, |clause| {
        let lits = map(c, &clause, |arg| {
            attr::call(c, &arg, "rcall", vec![a.value(1)])
        })?;
        // OR is loaded after the complete literal comprehension, not before it.
        construct(c, &super::tier1_nnf::OR, lits)
    })?;
    let expr = construct(c, &super::tier1_nnf::AND, clauses)?;
    distribute_call(c, expr)
}

fn isinstance(c: &Ctx<'_>, expr: &Value, classes: &[&'static ClassSpec]) -> Result<bool> {
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let mut classes = classes
        .iter()
        .map(|spec| global_class(c, spec))
        .collect::<Result<Vec<_>>>()?;
    let classes = if classes.len() == 1 {
        classes.remove(0)
    } else {
        Value::Tuple(classes)
    };
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(expr, &classes)
    } else {
        let result = base::construct(c, &function, vec![expr.clone(), classes], vec![])?;
        c.truthy(&result)
    }
}

fn distribute_call(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    base::call_global(
        c,
        MODULE,
        "distribute_AND_over_OR",
        vec![expr],
        vec![],
        |c, mut args| distribute(c, args.remove(0)),
    )
}

fn distribute_and_over_or(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    distribute(c, a.value(0))
}

fn distribute(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    bela_core::recursion::nested(|| distribute_inner(c, expr))?
}

fn distribute_inner(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    use super::tier1_nnf::{AND, OR};
    if !isinstance(c, &expr, &[&AND, &OR])? {
        let set = base::global_value(c, MODULE, "set", Value::Builtin("set"))?;
        let clauses = if matches!(set, Value::Builtin("set")) {
            Value::Shared(set::new(c, set::Flavor::Set)?.object())
        } else {
            base::construct(c, &set, vec![], vec![])?
        };
        let frozen = || {
            let tuple = Value::Tuple(vec![expr]);
            let frozen = base::global_value(c, MODULE, "frozenset", Value::Builtin("frozenset"))?;
            if matches!(frozen, Value::Builtin("frozenset")) {
                Ok(Value::Shared(
                    set::from_iterable(c, set::Flavor::FrozenSet, &tuple)?.object(),
                ))
            } else {
                base::construct(c, &frozen, vec![tuple], vec![])
            }
        };
        if !c.host.exports_containers() && set::of(&clauses).is_some() {
            // Exact native set: its add descriptor cannot be rebound.
            attr::call(c, &clauses, "add", vec![frozen()?])?;
        } else {
            attr::call_lazy(c, &clauses, "add", || Ok(vec![frozen()?]))?;
        }
        return construct(c, &super::cnf_object::CNF, vec![clauses]);
    }
    let method = if isinstance(c, &expr, &[&OR])? {
        "all_or"
    } else if isinstance(c, &expr, &[&AND])? {
        "all_and"
    } else {
        // Live isinstance/classes can change between the three checks.
        return Ok(Value::None);
    };
    let cnf = global_class(c, &super::cnf_object::CNF)?;
    // Resolve CNF.all_* before looking up _args or running recursive callbacks.
    attr::call_lazy(c, &cnf, method, || {
        map(c, &attr::get(c, &expr, "_args")?, |arg| {
            distribute_call(c, arg)
        })
    })
}
