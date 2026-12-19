//! Tensor matching composes live sympification, symmetry and mapping protocols.
use super::slim_te1_protocol::{call_table, instance, none};
use crate::object::{attr, base, copy, dict, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_tensor::tens;

const MODULE: &str = "sympy.tensor.tensor";
macro_rules! method {
    ($id:ident, $name:literal, $kernel:expr $(, $doc:literal)?) => {
        pub static $id: Op = Op::method(
            concat!("Tensor.", $name),
            concat!("sympy.tensor.tensor.Tensor.", $name),
            "Tensor",
            &[
                pos("self", Ty::Any),
                pos("expr", Ty::Any),
                opt("repl_dict", Ty::Any, Lit::None),
                opt("old", Ty::Any, Lit::Bool(false)),
            ],
            Ty::Any,
            $kernel,
        )
        .borrow_objects()$(.source_documentation(Some($doc)))?;
    };
}
method!(MATCHES, "matches", |c, a| matches(c, a, false));
method!(PLAIN, "_matches", |c, a| matches(c, a, true),
    "\n        This does not account for index symmetries of expr\n        "
);
crate::register_ops! { MATCHES, PLAIN }

fn copied(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if none(c, &value) {
        return Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()));
    }
    let value = if c.host.exports_containers() {
        value
    } else {
        copy::adopt_snapshot(c, value)?
    };
    attr::call(c, &value, "copy", vec![])
}
fn compare(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare(op, a, b)?)
}
fn canonical(c: &Ctx<'_>, object: &Value) -> Option<bela_core::Expr> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = object
        && tens::is_tensor(e)
    {
        Some(e.clone())
    } else {
        None
    }
}
fn head(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    if let Some(e) = canonical(c, object) {
        return Ok(Value::Expr(tens::component(&e).clone()));
    }
    attr::get(c, object, "head")
}
fn indices(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    if let Some(e) = canonical(c, object) {
        return Ok(Value::List(
            tens::expr::get_indices(&e)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    attr::call(c, object, "get_indices", vec![])
}
fn forms(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    if let Some(e) = canonical(c, object) {
        return Ok(Value::Set(
            tens::tensor::symmetrized_forms(&e)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    attr::call(c, object, "_get_symmetrized_forms", vec![])
}
fn negate(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = value
        && tens::is_index(e)
    {
        return Ok(Value::Expr(tens::neg(e)));
    }
    crate::raw_ops::negate(c, value)
}

fn matches(c: &Ctx<'_>, a: &Args, plain: bool) -> Result<Value> {
    let object = a.value(0);
    let expression =
        base::call_global(c, MODULE, "sympify", vec![a.value(1)], vec![], |c, args| {
            Ok(Value::Expr(c.sympify_expr(&args[0])?))
        })?;
    let result = copied(c, a.value(2))?;
    if compare(c, "==", &object, &expression)? {
        return Ok(result);
    }
    if !instance(c, &expression, MODULE, "Tensor")? {
        return Ok(Value::None);
    }
    if compare(c, "!=", &head(c, &object)?, &head(c, &expression)?)? {
        return Ok(Value::None);
    }
    if !plain {
        let forms = forms(c, &expression)?;
        let iterator = c.host.iterator(&forms)?;
        while let Some(form) = c.host.iter_next_object(&iterator)? {
            let found = if canonical(c, &object).is_some() {
                call_table(
                    c,
                    "Tensor._matches",
                    vec![object.clone(), form, result.clone()],
                    vec![("old".into(), a.value(3))],
                )?
            } else {
                attr::call_kw(
                    c,
                    &object,
                    "_matches",
                    vec![form, result.clone()],
                    vec![("old".into(), a.value(3))],
                )?
            };
            if !none(c, &found) {
                attr::call(c, &result, "update", vec![found])?;
                return Ok(result);
            }
        }
        return Ok(Value::None);
    }
    let left = indices(c, &object)?;
    let right = indices(c, &expression)?;
    let n = slot::len(c, &left)?;
    if n != slot::len(c, &right)? {
        return Ok(Value::None);
    }
    let n = slot::len(c, &left)?;
    for i in 0..n {
        let key = Value::int_u64(i as u64);
        let index = slot::get_item(c, &left, &key)?;
        let found = attr::call_lazy(c, &index, "matches", || {
            Ok(vec![slot::get_item(c, &right, &key)?])
        })?;
        if none(c, &found) {
            return Ok(Value::None);
        }
        let negative = negate(c, &index)?;
        let keys = attr::call(c, &result, "keys", vec![])?;
        if slot::contains(c, &keys, &negative)? {
            let negative = negate(c, &index)?;
            let previous = slot::get_item(c, &result, &negative)?;
            let previous = negate(c, &previous)?;
            let matched = slot::get_item(c, &found, &index)?;
            if compare(c, "!=", &previous, &matched)? {
                return Ok(Value::None);
            }
        }
        attr::call(c, &result, "update", vec![found])?;
    }
    Ok(result)
}
