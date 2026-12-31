//! Lazy conservative sorting with caller keys and source node counts.

use crate::object::{attr, base, dict, generator, iter, list, set, slot, sort};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::per_node::PerNode;
use bela_core::{Error, Expr, Node, Number};

pub static ORDERED: Op = Op::function(
    "ordered",
    "sympy.core.sorting.ordered",
    &[
        pos("seq", Ty::Any),
        opt("keys", Ty::Any, Lit::None),
        opt("default", Ty::Any, Lit::Bool(true)),
        opt("warn", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| Ok(ordered(c, (0..4).map(|i| a.value(i)).collect())),
)
.borrow_objects();

pub static NODES: Op = Op::function(
    "_nodes",
    "sympy.core.sorting._nodes",
    &[pos("e", Ty::Any)],
    Ty::Any,
    |c, a| nodes(c, &a.value(0)),
)
.borrow_objects();

pub fn plus(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Add, &a, &b)
}

pub fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let iterator = iter::of(c, value)?;
    let mut values = Vec::new();
    for _ in 0..3 {
        match c.host.next_object(&iterator)? {
            Some(value) => values.push(value),
            None => break,
        }
    }
    match values.len() {
        2 => Ok((values.remove(0), values.remove(0))),
        n if n < 2 => Err(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {n})"
        ))
        .into()),
        _ => Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into()),
    }
}

/// `_node_count(value)`.
pub fn node_count(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    count_nodes(c, value, &mut PerNode::default())
}

/// The count for a small tree of the ordinary classes.
fn count_directly(e: &Expr, budget: &mut i64) -> bool {
    *budget -= 1;
    *budget >= 0
        && match e.node() {
            Node::Symbol(_) | Node::Special(_) => true,
            Node::Add(args) | Node::Mul(args) => args.iter().all(|a| count_directly(a, budget)),
            Node::Pow(args) => args.iter().all(|a| count_directly(a, budget)),
            Node::Func(_, args) => args.iter().all(|a| count_directly(a, budget)),
            _ => matches!(e.as_number(), Some(Number::Integer(_) | Number::Rational(_))),
        }
}

fn count_nodes(c: &Ctx<'_>, value: &Value, counts: &mut PerNode<Value>) -> Result<Value> {
    // A user class may answer differently each time.
    let expr = c.host.native_expression(value)?;
    let expr = expr.filter(|e| !e.has_impure_opaque());
    if let Some(expr) = &expr {
        let mut left = 256;
        if count_directly(expr, &mut left) {
            return Ok(Value::int(256 - left));
        }
        if let Some(count) = counts.get(expr) {
            return Ok(count);
        }
    }
    let args = if !c.host.exports_containers()
        && let Value::Expr(expr) = value
    {
        if matches!(expr.as_number(), Some(Number::Float(_))) {
            return Ok(Value::Float(0.5));
        }
        Value::Tuple(expr.args().iter().cloned().map(Value::Expr).collect())
    } else {
        if c.truthy(&attr::get(c, value, "is_Float")?)? {
            return Ok(Value::Float(0.5));
        }
        attr::get(c, value, "args")?
    };
    let mut count = Value::int(0);
    for arg in iter::items(c, &args)? {
        count = plus(c, count, count_nodes(c, &arg, counts)?)?;
    }
    let count = plus(c, Value::int(1), count)?;
    if let Some(expr) = &expr {
        counts.keep(expr, &count);
    }
    Ok(count)
}

pub fn nodes(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let basic = base::global_value(c, "sympy.core.basic", "Basic", Value::Class("Basic".into()))?;
    let derivative = base::global_value(
        c,
        "sympy.core.function",
        "Derivative",
        Value::Class("Derivative".into()),
    )?;
    if c.host.instance_of(value, &basic)? {
        if c.host.instance_of(value, &derivative)? {
            let (expr, variables) = if !c.host.exports_containers()
                && let Value::Expr(e) = value
            {
                (
                    Value::Expr(e.args()[0].clone()),
                    Value::Tuple(e.args()[1..].iter().cloned().map(Value::Expr).collect()),
                )
            } else {
                (
                    attr::get(c, value, "expr")?,
                    attr::get(c, value, "variable_count")?,
                )
            };
            let inner = nodes(c, &expr)?;
            let mut count = Value::int(0);
            for value in iter::items(c, &variables)? {
                let (_, order) = pair(c, &value)?;
                let order = &order;
                let number = if !c.host.exports_containers()
                    && let Value::Expr(e) = order
                {
                    e.as_number().is_some()
                } else {
                    c.truthy(&attr::get(c, order, "is_Number")?)?
                };
                count = plus(
                    c,
                    count,
                    if number {
                        order.clone()
                    } else {
                        nodes(c, order)?
                    },
                )?;
            }
            return plus(c, inner, count);
        }
        return node_count(c, value);
    }
    if c.host.iterable(value)? {
        let mut count = Value::int(0);
        for value in iter::items(c, value)? {
            count = plus(c, count, nodes(c, &value)?)?;
        }
        return plus(c, Value::int(1), count);
    }
    if c.host
        .instance_of(value, &Value::Class("builtins.dict".into()))?
    {
        let mut count = Value::int(0);
        let pairs = if let Value::Dict(items) = value {
            items.clone()
        } else if let Some(state) = dict::of(value) {
            dict::items(c, &state)?
        } else {
            iter::items(c, &attr::call(c, value, "items", vec![])?)?
                .iter()
                .map(|value| pair(c, value))
                .collect::<Result<Vec<_>>>()?
        };
        for (key, value) in pairs {
            count = plus(c, count, plus(c, nodes(c, &key)?, nodes(c, &value)?)?)?;
        }
        return plus(c, Value::int(1), count);
    }
    Ok(Value::int(1))
}

pub fn key(c: &Ctx<'_>, function: &Value, value: Value) -> Result<Value> {
    match function {
        Value::Builtin("ordered._nodes") => nodes(c, &value),
        Value::Builtin("ordered.default_sort_key") => {
            c.host
                .call_operation(c, &super::default_sort_key::DEFAULT_SORT_KEY, vec![value])
        }
        _ => base::construct(c, function, vec![value], vec![]),
    }
}

/// `default_sort_key(value)` is so large that it can't be hashed: a tuple
/// doesn't remember its hash (before Python 3.14), and hashing walks through
/// every occurrence of a shared part.
fn has_large_key(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    fn fits(e: &bela_core::Expr, budget: &mut usize) -> bool {
        *budget != 0 && {
            *budget -= 1;
            e.args().iter().all(|a| fits(a, budget))
        }
    }
    Ok(c.host
        .native_expression(value)?
        .is_some_and(|e| !fits(&e, &mut 256)))
}

/// Whether `function` is `default_sort_key`.
fn is_default_key(c: &Ctx<'_>, function: &Value) -> Result<bool> {
    if let Value::Builtin(name) = function {
        return Ok(*name == "ordered.default_sort_key");
    }
    let default = base::global_value(c, "sympy.core.sorting", "default_sort_key", Value::None)?;
    Ok(c.host.same_object(function, &default))
}

pub fn unique(c: &Ctx<'_>, group: &Value) -> Result<Value> {
    let mut seen = set::new(c, set::Flavor::Set)?;
    let result = list::new(vec![]);
    let mut output = Vec::new();
    for value in iter::items(c, group)? {
        let fresh = (|| -> Result<bool> {
            if set::contains(c, &seen, &value)? {
                return Ok(false);
            }
            set::add(c, &seen, value.clone())?;
            Ok(true)
        })();
        match fresh {
            Ok(true) => output.push(value),
            Ok(false) => {}
            Err(error) if crate::exception_class(&error) == Some("TypeError") => {
                if !slot::contains(c, &Value::Shared(result.object()), &value)? {
                    output.push(value.clone());
                    list::append(&result, value)?;
                }
                seen = set::new(c, set::Flavor::Set)?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(Value::List(output))
}

pub fn ordered(c: &Ctx<'_>, mut values: Vec<Value>) -> Value {
    values.extend([Value::None, Value::None, Value::None]);
    let core = c.core.clone();
    let mut initialized = false;
    let mut index = 0;
    generator::generator(values, move |context, values| {
        let c = &Ctx::new(&core, context.host);
        if !initialized {
            let groups = dict::new(dict::Flavor::Dict);
            // The groups by a large key, with their places among all.
            let mut large: Vec<(usize, Value, Value)> = vec![];
            let function = if c.truthy(&values[1])? {
                let keys = values[1].clone();
                if c.host
                    .instance_of(&keys, &Value::Class("builtins.list".into()))?
                    || c.host
                        .instance_of(&keys, &Value::Class("builtins.tuple".into()))?
                {
                    let mut keys = iter::items(c, &keys)?;
                    if keys.is_empty() {
                        return Err(Error::Index("pop from empty list".into()).into());
                    }
                    let first = keys.remove(0);
                    values[1] = Value::List(keys);
                    Some(first)
                } else {
                    values[1] = Value::List(vec![]);
                    Some(keys)
                }
            } else {
                if !c.truthy(&values[2])? {
                    return Err(Error::InvalidArgument(
                        "if default=False then keys must be provided".into(),
                    )
                    .into());
                }
                None
            };
            values[6] = function.clone().unwrap_or(Value::None);
            let iterator = iter::of(c, &values[0])?;
            while let Some(value) = c.host.next_object(&iterator)? {
                let k = match &function {
                    Some(f) => key(c, f, value.clone())?,
                    None => Value::None,
                };
                let is_large = match &function {
                    Some(f) => has_large_key(c, &value)? && is_default_key(c, f)?,
                    None => false,
                };
                let mut group = if is_large {
                    Value::None
                } else {
                    dict::get(c, &groups, &k, Value::None)?
                };
                let mut found = !(group.is_none() || c.host.same_object(&group, &Value::None));
                for (_, other, members) in large.iter().filter(|_| !found) {
                    if c.host.same_object(other, &k) || c.host.eq(other, &k)? {
                        group = members.clone();
                        found = true;
                        break;
                    }
                }
                if !found {
                    group = Value::Shared(list::new(vec![]).object());
                    if is_large {
                        let place = dict::items(c, &groups)?.len() + large.len();
                        large.push((place, k, group.clone()));
                    } else {
                        dict::set_item(c, &groups, k, group.clone())?;
                    }
                }
                if let Some(state) = list::of(&group) {
                    list::append(&state, value)?;
                } else {
                    attr::call(c, &group, "append", vec![value])?;
                }
            }
            let mut pairs = dict::items(c, &groups)?;
            for (place, k, group) in large {
                pairs.insert(place, (k, group));
            }
            let pairs = Value::List(
                pairs
                    .into_iter()
                    .map(|(k, v)| Value::Tuple(vec![k, v]))
                    .collect(),
            );
            values[4] = Value::List(iter::items(c, &sort::sorted(c, &pairs, None, None)?)?);
            initialized = true;
        }
        loop {
            if !values[5].is_none() {
                if let Some(value) = crate::with_iter_host(c.host, || c.host.next_item(&values[5]))?
                {
                    return Ok(Some(value));
                }
                values[5] = Value::None;
            }
            let pairs = match &values[4] {
                Value::List(pairs) => pairs,
                _ => return Err(Error::Runtime("ordered groups are not a list".into()).into()),
            };
            if index == pairs.len() {
                return Ok(None);
            }
            let pair = iter::items(c, &pairs[index])?;
            index += 1;
            let mut group = pair[1].clone();
            if c.host.len_object(&group)? > 1 {
                if c.truthy(&values[1])? {
                    group = ordered(
                        c,
                        vec![
                            group,
                            values[1].clone(),
                            values[2].clone(),
                            values[3].clone(),
                        ],
                    );
                } else if c.truthy(&values[2])? {
                    let node_key = base::global_value(
                        c,
                        "sympy.core.sorting",
                        "_nodes",
                        Value::Builtin("ordered._nodes"),
                    )?;
                    let sort_key = base::global_value(
                        c,
                        "sympy.core.sorting",
                        "default_sort_key",
                        Value::Builtin("ordered.default_sort_key"),
                    )?;
                    group = ordered(
                        c,
                        vec![
                            group,
                            Value::Tuple(vec![node_key, sort_key]),
                            Value::Bool(false),
                            values[3].clone(),
                        ],
                    );
                } else if c.truthy(&values[3])? {
                    let unique = base::call_global(
                        c,
                        "sympy.utilities.iterables",
                        "uniq",
                        vec![group.clone()],
                        vec![],
                        |c, args| unique(c, &args[0]),
                    )?;
                    let unique = Value::List(iter::items(c, &unique)?);
                    if c.host.len_object(&unique)? > 1 {
                        return Err(Error::InvalidArgument(format!(
                            "not enough keys to break ties: {}",
                            c.host.to_str(&unique)?
                        ))
                        .into());
                    }
                }
            }
            values[5] = iter::of(c, &group)?;
        }
    })
}

crate::register_ops! { ORDERED, NODES, }
