//! Canonical expression, container, and fallback object ordering keys.

use crate::object::{attr, base, iter, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_core::order::{Items, Key, SortKeyCall, SortKeys};
use std::cell::RefCell;
use std::collections::HashMap;

pub static DEFAULT_SORT_KEY: Op = Op::function(
    "default_sort_key",
    "sympy.core.sorting.default_sort_key",
    &[pos("item", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    default_sort_key,
)
.borrow_objects();

/// The largest key (in items) that is built without looking for shared parts.
const SMALL_KEY: usize = 512;

/// The host's tuples for the shared parts of the large keys built last. The
/// keys of two expressions have the same object for a common part, so that
/// comparing them doesn't walk through it.
#[derive(Default)]
struct SharedParts {
    /// The parts of keys with the numbers of this context, by address. The
    /// entry keeps the address in use.
    tuples: HashMap<usize, (Items, Value)>,
    context: Option<bela_core::Context>,
}

/// The shared parts kept at most.
const KEPT_PARTS: usize = 1 << 14;

thread_local! {
    static SHARED_PARTS: RefCell<SharedParts> = RefCell::default();
}

fn clear_shared_parts() {
    drop(SHARED_PARTS.take());
}

fn atom(c: &Ctx<'_>, key: &Key) -> Value {
    match key {
        Key::Int(n) => Value::int(*n),
        Key::Bool(b) => Value::Bool(*b),
        Key::Float(f) => Value::Float(*f),
        Key::Str(s) => Value::str(s.as_ref()),
        Key::Num(n) => Value::Expr(n.expr(c.core)),
        Key::DummyIndex(i) => match i.to_i64() {
            Some(i) => Value::int(i),
            None => Value::Expr(c.core.number(bela_core::Number::Integer((**i).clone()))),
        },
        Key::Tuple(_) => unreachable!("not an atom"),
    }
}

/// Whether a key has at most `budget` items.
fn is_small(key: &Key, budget: &mut usize) -> bool {
    *budget != 0 && {
        *budget -= 1;
        match key {
            Key::Tuple(items) => items
                .iter()
                .all(|k| is_small(k, budget)),
            _ => true,
        }
    }
}

fn small_key(c: &Ctx<'_>, key: &Key) -> Value {
    match key {
        Key::Tuple(items) => Value::Tuple(items.iter().map(|k| small_key(c, k)).collect()),
        _ => atom(c, key),
    }
}

/// The value of a key, with one host tuple for each of its shared parts.
fn large_key(c: &Ctx<'_>, key: &Key) -> Result<Value> {
    let Key::Tuple(items) = key else {
        return Ok(atom(c, key));
    };
    let known = SHARED_PARTS.with_borrow(|parts| {
        let (_, value) = parts.tuples.get(&items.id())?;
        Some(value.clone())
    });
    if let Some(known) = known {
        return Ok(known);
    }
    let values: Vec<_> = items
        .iter()
        .map(|k| bela_core::recursion::with_stack(|| large_key(c, k)))
        .collect::<Result<_>>()?;
    let value = c.host.tuple_value(&Value::Tuple(values))?;
    SHARED_PARTS.with_borrow_mut(|parts| {
        let entry = (items.clone(), value.clone());
        parts.tuples.insert(items.id(), entry);
    });
    Ok(value)
}

fn materialize(c: &Ctx<'_>, key: &Key) -> Result<Value> {
    if is_small(key, &mut { SMALL_KEY }) {
        return Ok(small_key(c, key));
    }
    crate::object::memo::register_clearer(clear_shared_parts);
    let fits = SHARED_PARTS.with_borrow(|parts| {
        parts.tuples.len() < KEPT_PARTS
            && parts.context.as_ref().is_some_and(|x| x.ptr_eq(c.core))
    });
    if !fits {
        clear_shared_parts();
        SHARED_PARTS.with_borrow_mut(|parts| parts.context = Some(c.core.clone()));
    }
    large_key(c, key)
}

fn expression_key(c: &Ctx<'_>, expr: &bela_core::Expr) -> Result<Value> {
    let key = SortKeys.key_with_call(expr, SortKeyCall::Keyword);
    if let Some(error) = bela_core::take_pending_error() {
        return Err(error.into());
    }
    materialize(c, &key)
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
