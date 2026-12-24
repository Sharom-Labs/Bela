//! Canonical expression, container, and fallback object ordering keys.

use crate::object::{attr, base, iter, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_core::order::{Key, SortKeyCall, SortKeys};

pub static DEFAULT_SORT_KEY: Op = Op::function(
    "default_sort_key",
    "sympy.core.sorting.default_sort_key",
    &[pos("item", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    default_sort_key,
)
.borrow_objects();

fn materialize(c: &Ctx<'_>, key: &Key) -> Value {
    match key {
        Key::Int(n) => Value::int(*n),
        Key::Bool(b) => Value::Bool(*b),
        Key::Float(f) => Value::Float(*f),
        Key::Str(s) => Value::str(s.as_ref()),
        Key::Num(n) => Value::Expr(n.expr(c.core)),
        Key::Tuple(items) => Value::Tuple(
            items
                .iter()
                .map(|k| bela_core::recursion::with_stack(|| materialize(c, k)))
                .collect(),
        ),
    }
}

fn expression_key(c: &Ctx<'_>, expr: &bela_core::Expr) -> Result<Value> {
    let key = SortKeys.key_with_call(expr, SortKeyCall::Keyword);
    if let Some(error) = bela_core::take_pending_error() {
        return Err(error.into());
    }
    Ok(materialize(c, &key))
}

fn instance(c: &Ctx<'_>, value: &Value, name: &'static str) -> Result<bool> {
    let class = c
        .host
        .module_value("builtins", name, Value::Class(name.into()))?;
    c.host.instance_of(value, &class)
}

fn key(c: &Ctx<'_>, item: &Value, order: &Value) -> Result<Value> {
    if let Some(expr) = c.host.basic_expr(item)? {
        if c.host.exports_containers() {
            let basic =
                base::global_value(c, "sympy.core.basic", "Basic", Value::Class("Basic".into()))?;
            let class = attr::get(c, item, "__class__")?;
            let method = attr::get(c, &class, "sort_key")?;
            let default = attr::get(c, &basic, "sort_key")?;
            if !c.host.same_object(&method, &default) {
                return attr::call_kw(
                    c,
                    item,
                    "sort_key",
                    vec![],
                    vec![("order".into(), order.clone())],
                );
            }
        }
        if !c.host.same_object(order, &Value::None) && !expr.args().is_empty() {
            return Err(Error::NotImplemented("default_sort_key with an order".into()).into());
        }
        return expression_key(c, &expr);
    }
    let mut item = item.clone();
    let string = instance(c, &item, "str")?;
    let dictionary = instance(c, &item, "dict")?;
    let (class_index, args) = if !string && (dictionary || c.host.iterable(&item)?) {
        let unordered = dictionary || instance(c, &item, "set")?;
        let values = if let Value::Dict(pairs) = &item {
            Value::Tuple(
                pairs
                    .iter()
                    .map(|(k, v)| Value::Tuple(vec![k.clone(), v.clone()]))
                    .collect(),
            )
        } else if dictionary {
            attr::call(c, &item, "items", vec![])?
        } else {
            item.clone()
        };
        let mut keys = Vec::new();
        let iterator = iter::of(c, &values)?;
        while let Some(value) = c.host.next_object(&iterator)? {
            keys.push(key(c, &value, order)?);
        }
        if unordered {
            let values = Value::Shared(list::new(keys).object());
            attr::call(c, &values, "sort", vec![])?;
            keys = iter::items(c, &values)?;
        }
        (
            10,
            Value::Tuple(vec![Value::int(keys.len() as i64), Value::Tuple(keys)]),
        )
    } else {
        if !string {
            match c.host.sympify_with(
                c.core,
                &item,
                &crate::context::SympifyOptions {
                    strict: true,
                    ..Default::default()
                },
            ) {
                Ok(converted) => {
                    if c.host.basic_expr(&converted)?.is_some() {
                        return key(c, &converted, &Value::None);
                    }
                    item = converted;
                }
                Err(error) => {
                    if !c
                        .host
                        .exception_matches(&error, &Value::Class("SympifyError".into()))?
                    {
                        return Err(error);
                    }
                }
            }
        }
        (
            0,
            Value::Tuple(vec![
                Value::int(1),
                Value::Tuple(vec![Value::str(&c.host.to_str(&item)?)]),
            ]),
        )
    };
    let class = attr::get(c, &item, "__class__")?;
    let mut name = attr::get(c, &class, "__name__")?;
    if matches!(&name, Value::Str(s) if s.as_ref() == "type") {
        if let Some(function) = c.host.function_reference(&item)? {
            name = Value::str(match function {
                bela_core::raw::FunctionRef::Head(_) => "UndefinedFunction",
                bela_core::raw::FunctionRef::Builtin(_) => "FunctionClass",
            });
        }
    }
    let one = c.core.one();
    Ok(Value::Tuple(vec![
        Value::Tuple(vec![Value::int(class_index), Value::int(0), name]),
        args,
        expression_key(c, &one)?,
        Value::Expr(one),
    ]))
}

fn default_sort_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    key(c, &a.value(0), &a.value(1))
}

crate::register_ops! { DEFAULT_SORT_KEY, }
