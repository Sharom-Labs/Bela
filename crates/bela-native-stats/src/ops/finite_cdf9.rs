//! FinitePSpace's local sorting key through the general function mechanism.
use crate::object::{attr, base, callable, slot, sort};
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};

pub const MODULE: &str = "sympy.stats.frv";

pub static FINITEPSPACE_SORTED_CDF: Op = Op::method(
    "FinitePSpace.sorted_cdf",
    "sympy.stats.frv.FinitePSpace.sorted_cdf",
    "FinitePSpace",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        opt("python_float", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    sorted_cdf,
)
.borrow_objects();

// Private table kernel used by the general Python function materializer.
pub static KEY: Op = Op::function(
    "_finite_cdf_key",
    "sympy_bela._runtime.finite_cdf_key",
    &[pos("_captures", Ty::Any), pos("val_cumprob", Ty::Any)],
    Ty::Any,
    |c, a| slot::get_item(c, &a.value(1), &Value::int(1)),
)
.borrow_objects();

// Source global resolution includes builtin fallback, but never replaces a
// monkeypatched module binding. Preserve returned caller objects as objects.
pub fn global_call(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    const MISSING: &str = "_finite_cdf_missing_global";
    let function = base::global_value(c, MODULE, name, Value::Builtin(MISSING))?;
    let function = if matches!(function, Value::Builtin(MISSING)) {
        c.host
            .module_value("builtins", name, Value::Builtin(MISSING))?
    } else {
        function
    };
    if matches!(function, Value::Builtin(MISSING)) {
        return Err(bela_core::Error::Name(format!("name '{name}' is not defined")).into());
    }
    c.host.call_kw_preserving(&function, args, kwargs)
}

pub fn sorted_cdf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cdf = attr::call(c, &a.value(0), "compute_cdf", vec![a.value(1)])?;
    let cdf = if c.host.exports_containers() {
        cdf
    } else {
        crate::object::copy::adopt_snapshot(c, cdf)?
    };
    let pairs = attr::call(c, &cdf, "items", vec![])?;
    let key = callable::function(callable::Function {
        op: &KEY,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname: "FinitePSpace.sorted_cdf.<locals>.<lambda>",
        module: MODULE,
    });
    let sorted = if c.host.exports_containers() {
        let pairs = global_call(c, "list", vec![pairs], vec![])?;
        global_call(c, "sorted", vec![pairs], vec![("key".into(), key)])?
    } else {
        sort::sorted(c, &pairs, Some(key), None)?
    };
    if !c.host.truthy(&a.value(2))? {
        return Ok(sorted);
    }
    let mut result = Vec::new();
    let iterator = crate::object::iter::of(c, &sorted)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let iterator = c.host.unpack_iterator(&pair)?;
        let mut values = Vec::new();
        for _ in 0..3 {
            match c.host.next_object(&iterator)? {
                Some(value) => values.push(value),
                None => break,
            }
        }
        if values.len() != 2 {
            return Err(bela_core::Error::Unpack {
                expected: 2,
                got: values.len(),
            }
            .into());
        }
        let probability = if c.host.exports_containers() {
            global_call(c, "float", vec![values[1].clone()], vec![])?
        } else {
            Value::Float(c.host.float(&values[1])?)
        };
        result.push(Value::Tuple(vec![values[0].clone(), probability]));
    }
    Ok(Value::List(result))
}

crate::register_ops! { FINITEPSPACE_SORTED_CDF, KEY, }
