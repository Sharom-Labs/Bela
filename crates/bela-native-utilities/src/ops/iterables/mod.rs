//! `sympy.utilities.iterables` on values: the generators run the
//! index-level algorithms of `bela_combinatorics::iterables` and map the
//! indices to the caller's items; the sequence helpers compare items with
//! the host's equality, hash and order, as SymPy's do with Python's.

pub mod combos;
pub mod derange;
pub mod graphs;
pub mod parts;
pub mod rotate;
pub mod seq;
pub mod streams;

use std::collections::HashMap;

use num_traits::ToPrimitive;
use bela_core::order::{node_count, sort_key};

use crate::context::Ctx;
use crate::context::readers::{integer, list, type_error, value_error};
use crate::error::Result;
use crate::integer_input::as_int;
use crate::value::Value;

/// The items of a running generator: None at its end.
pub type Stream = Box<dyn FnMut(&Ctx<'_>) -> Result<Option<Value>> + Send>;

/// A generator function's result: `start` (the body up to its first
/// `yield`) runs at the first `next()`, as Python's does, and gives the
/// stream of items; the first error or the end finishes it.
pub fn generator(start: impl FnOnce(&Ctx<'_>) -> Result<Stream> + Send + 'static) -> Value {
    let mut start = Some(start);
    let mut stream: Option<Stream> = None;
    let mut done = false;
    Value::iter(move || {
        if done {
            return Ok(None);
        }
        crate::iter_ctx(|ctx| {
            if let Some(f) = start.take() {
                match f(ctx) {
                    Ok(s) => stream = Some(s),
                    Err(e) => {
                        done = true;
                        return Err(e);
                    }
                }
            }
            let r = match &mut stream {
                Some(s) => s(ctx),
                None => Ok(None),
            };
            if !matches!(r, Ok(Some(_))) {
                done = true;
            }
            r
        })
    })
}

pub fn boxed(f: impl FnMut(&Ctx<'_>) -> Result<Option<Value>> + Send + 'static) -> Stream {
    Box::new(f)
}

/// The stream of one item.
pub fn once(v: Value) -> Stream {
    let mut v = Some(v);
    boxed(move |_| Ok(v.take()))
}

/// The stream of no items.
pub fn nothing() -> Stream {
    boxed(|_| Ok(None))
}

/// The stream of an iterator's items.
pub fn stream(mut it: impl Iterator<Item = Value> + Send + 'static) -> Stream {
    boxed(move |_| Ok(it.next()))
}

/// `iter(v)`, a `str`'s characters and a dict's keys included.
pub fn iterator(ctx: &Ctx<'_>, v: &Value) -> Result<Value> {
    match v {
        Value::Str(_) | Value::Dict(_) => {
            let mut items = list(ctx, v)?.into_iter();
            Ok(Value::iter(move || Ok(items.next())))
        }
        _ => ctx.host.iterator(v),
    }
}

/// SymPy's `as_int(v)` as a machine integer.
pub fn as_i64(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    as_int(ctx, v)?
        .to_i64()
        .ok_or_else(|| value_error("integer out of range"))
}

/// An integer operand (`range(n)`, an index) as a machine integer.
pub fn int_arg(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    integer(ctx, v)?
        .to_i64()
        .ok_or_else(|| value_error("integer out of range"))
}

pub fn int_list(v: &[i64]) -> Value {
    Value::List(v.iter().map(|&i| Value::int(i)).collect())
}

pub fn int_tuple(v: &[i64]) -> Value {
    Value::Tuple(v.iter().map(|&i| Value::int(i)).collect())
}

/// `items[i]` for `i` in `idx`.
pub fn pick(items: &[Value], idx: impl IntoIterator<Item = usize>) -> Vec<Value> {
    idx.into_iter().map(|i| items[i].clone()).collect()
}

/// The keys of a Python dict or set being built: items numbered in order
/// of first appearance, by hash and equality.
#[derive(Default)]
pub struct Index {
    buckets: HashMap<i64, Vec<usize>>,
    pub keys: Vec<Value>,
}

impl Index {
    /// The number of `v`, if it is a key (a `TypeError` when unhashable).
    pub fn find(&self, ctx: &Ctx<'_>, v: &Value) -> Result<Option<usize>> {
        let h = ctx.host.hash_value(v)?;
        if let Some(bucket) = self.buckets.get(&h) {
            for &i in bucket {
                if ctx.host.eq(&self.keys[i], v)? {
                    return Ok(Some(i));
                }
            }
        }
        Ok(None)
    }

    /// The number of `v`, added as a new key when it is not one.
    pub fn add(&mut self, ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
        if let Some(i) = self.find(ctx, v)? {
            return Ok(i);
        }
        let h = ctx.host.hash_value(v)?;
        let i = self.keys.len();
        self.buckets.entry(h).or_default().push(i);
        self.keys.push(v.clone());
        Ok(i)
    }
}

/// The class of each item (numbered in order of first appearance, by hash
/// and equality) and the first item of each class.
pub fn classes(ctx: &Ctx<'_>, items: &[Value]) -> Result<(Vec<usize>, Vec<Value>)> {
    let mut index = Index::default();
    let mut cls = Vec::with_capacity(items.len());
    for x in items {
        cls.push(index.add(ctx, x)?);
    }
    Ok((cls, index.keys))
}

/// `multiset(items)` as `(item, count)` in order of first appearance; a
/// `TypeError` for unhashable items.
pub fn counts(ctx: &Ctx<'_>, items: &[Value]) -> Result<Vec<(Value, usize)>> {
    let (cls, keys) = classes(ctx, items)?;
    let mut n = vec![0usize; keys.len()];
    for c in cls {
        n[c] += 1;
    }
    Ok(keys.into_iter().zip(n).collect())
}

/// `group(items, multiple=False)`: the runs of equal items as (first item,
/// length).
pub fn runs_of(ctx: &Ctx<'_>, items: &[Value]) -> Result<Vec<(Value, usize)>> {
    let mut out: Vec<(Value, usize)> = vec![];
    for x in items {
        if let Some(last) = out.last_mut()
            && ctx.host.eq(&last.0, x)?
        {
            last.1 += 1;
            continue;
        }
        out.push((x.clone(), 1));
    }
    Ok(out)
}

/// Python's stable `sorted(items)` given its `<` (which may fail).
pub use crate::iter_support::sorted_by;

/// `list(ordered(items))`: strings by their text, numbers and expressions
/// by node count and `default_sort_key`; any other items by the host's
/// `<`.
pub fn ordered(ctx: &Ctx<'_>, items: Vec<Value>) -> Result<Vec<Value>> {
    if items.len() < 2 {
        return Ok(items);
    }
    let texts: Option<Vec<String>> = items.iter().map(|v| ctx.string_value(v)).collect();
    if let Some(texts) = texts {
        let mut keyed: Vec<(String, Value)> = texts.into_iter().zip(items).collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        return Ok(keyed.into_iter().map(|p| p.1).collect());
    }
    if items
        .iter()
        .all(|v| matches!(v, Value::Int(_) | Value::Expr(_)))
    {
        let mut keyed = Vec::with_capacity(items.len());
        for v in items {
            let e = ctx.sympify_expr(&v)?;
            keyed.push((node_count(&e), sort_key(&e), v));
        }
        keyed.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(&b.1))
        });
        return Ok(keyed.into_iter().map(|p| p.2).collect());
    }
    sorted_by(items, |a, b| ctx.host.compare("<", a, b))
}

/// `''.join(items)`.
pub fn join(ctx: &Ctx<'_>, items: &[Value]) -> Result<Value> {
    let mut out = String::new();
    for (i, x) in items.iter().enumerate() {
        match ctx.string_value(x) {
            Some(s) => out.push_str(&s),
            None => {
                return Err(type_error(format!(
                    "sequence item {i}: expected str instance, {} found",
                    ctx.host.type_name(x)
                )));
            }
        }
    }
    Ok(Value::str(&out))
}

/// `type(like)(items)` for the containers the helpers rebuild: a list,
/// tuple or set of the items, or the host class called on them.
pub fn rebuild(ctx: &Ctx<'_>, like: &Value, items: Vec<Value>) -> Result<Value> {
    match like {
        Value::List(_) => Ok(Value::List(items)),
        Value::Tuple(_) => Ok(Value::Tuple(items)),
        Value::Set(_) => Ok(Value::Set(items)),
        Value::FrozenSet(_) => Ok(Value::FrozenSet(items)),
        // `Tuple(*items)`.
        Value::Expr(_) => ctx.call_value(&ctx.host.class_of(like)?, items),
        _ => ctx.call_value(&ctx.host.class_of(like)?, vec![Value::List(items)]),
    }
}

/// A sequence read for slicing: its items, and `seq[a:b]` rebuilt as the
/// same kind of sequence (a `str` joined from its characters).
pub struct Seq {
    like: Value,
    text: bool,
    pub items: Vec<Value>,
}

impl Seq {
    pub fn read(ctx: &Ctx<'_>, v: &Value) -> Result<Seq> {
        Ok(Seq {
            like: v.clone(),
            text: ctx.string_value(v).is_some(),
            items: list(ctx, v)?,
        })
    }

    pub fn is_text(&self) -> bool {
        self.text
    }

    /// A sequence of the same type holding `items`.
    pub fn of(&self, ctx: &Ctx<'_>, items: Vec<Value>) -> Result<Value> {
        if self.text {
            return join(ctx, &items);
        }
        rebuild(ctx, &self.like, items)
    }

    /// `seq[a:b]` (`a <= b <= len`).
    pub fn slice(&self, ctx: &Ctx<'_>, a: usize, b: usize) -> Result<Value> {
        self.of(ctx, self.items[a..b].to_vec())
    }
}

/// Whether the error is the `TypeError` of hashing an unhashable item.
pub fn unhashable(ctx: &Ctx<'_>, e: &crate::error::NativeError) -> bool {
    ctx.host.is_type_error(e)
}
