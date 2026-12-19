//! Free-group construction shared by the Python and C adapters.
//!
//! Runtime class construction, tuple identity and hashing are host
//! services. The accepted symbols, validation order, rank, generators and
//! cache key are decided here, not in a Python implementation.

use std::sync::Arc;

use bela_core::Error;

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::free_groups::FreeGroupValue;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

pub static FREE_GROUP: Op = Op::function(
    "free_group",
    "sympy.combinatorics.free_groups.free_group",
    &[pos("symbols", Ty::Any)],
    Ty::Any,
    |ctx, args| group_and_generators(ctx, args, false),
)
.borrow_objects();

pub static XFREE_GROUP: Op = Op::function(
    "xfree_group",
    "sympy.combinatorics.free_groups.xfree_group",
    &[pos("symbols", Ty::Any)],
    Ty::Any,
    |ctx, args| group_and_generators(ctx, args, true),
)
.borrow_objects();

pub static FREE_GROUP_NEW: Op = Op::method(
    "FreeGroup.__new__",
    "sympy.combinatorics.free_groups.FreeGroup.__new__",
    "FreeGroup",
    &[pos("cls", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    |ctx, args| construct(ctx, args.value(0), args.value(1)),
)
.borrow_objects()
.fast(crate::Fast::FreeGroupSymbol);

fn group_and_generators(ctx: &Ctx<'_>, args: &Args, nested: bool) -> Result<Value> {
    // The host resolves the runtime's FreeGroup constructor. Python can
    // replace that name or subclass the class; the normal constructor
    // enters FREE_GROUP_NEW above. Native hosts construct it directly.
    let group = ctx.host.construct_free_group(ctx, args.value(0))?;
    let generators = ctx.host.free_group_generators(&group)?;
    if nested {
        return Ok(Value::Tuple(vec![group, generators]));
    }
    let tuple = ctx.host.tuple_value(&generators)?;
    let mut result = vec![group];
    result.extend(ctx.host.tuple_items(&tuple)?);
    Ok(Value::Tuple(result))
}

/// `FreeGroup.__new__(cls, symbols)`, including the reference's hash-only
/// cache key. The host supplies its own object cache so clearing or
/// replacing Python's cache remains observable.
pub fn construct(ctx: &Ctx<'_>, cls: Value, given: Value) -> Result<Value> {
    let symbols = parse_symbols(ctx, &given)?;
    let symbol_items = ctx.host.tuple_items(&symbols)?;
    let name = ctx.host.free_group_class_name(&cls)?;
    let key = Value::Tuple(vec![
        name,
        symbols.clone(),
        Value::int(symbol_items.len() as i64),
    ]);
    let hash = ctx.host.hash_value(&key)?;
    ctx.host.make_free_group(
        &cls,
        crate::free_groups::GROUP.value(Arc::new(FreeGroupValue {
            symbols,
            symbol_items,
            hash,
        })),
        &crate::free_groups::GROUP_FACTORY,
    )
}

fn named(ctx: &Ctx<'_>, given: Value, seq: bool) -> Result<Value> {
    let op = &crate::ops::symbols::SYMBOLS;
    let kwargs: Vec<(String, Value)> = if seq {
        vec![("seq".into(), Value::Bool(true))]
    } else {
        vec![]
    };
    let args = bind(op, vec![given], kwargs)?;
    ctx.host.tuple_value(&op.run(ctx, &args)?)
}

/// `all(predicate(x) for x in sequence)`, retaining short-circuiting and
/// separate iterator passes. A user sequence may change between passes.
fn all(
    ctx: &Ctx<'_>,
    sequence: &Value,
    predicate: impl Fn(&Ctx<'_>, &Value) -> Result<bool>,
) -> Result<bool> {
    let iterator = ctx.host.iterator(sequence)?;
    while let Some(item) = ctx.host.next_item(&iterator)? {
        if !predicate(ctx, &item)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn parse_symbols(ctx: &Ctx<'_>, given: &Value) -> Result<Value> {
    // In particular, numeric zero and identity words mean the empty
    // alphabet. Do not validate their types before this truth test.
    if !ctx.truthy(given)? {
        return ctx.host.tuple_value(&Value::Tuple(vec![]));
    }
    if ctx.string_value(given).is_some() {
        return named(ctx, given.clone(), true);
    }
    if ctx.host.is_expression(given)? || ctx.host.is_free_group_word(given, &crate::free_groups::WORD_TEST)? {
        return ctx.host.tuple_value(&Value::Tuple(vec![given.clone()]));
    }
    if ctx.host.is_sequence(given)? {
        if all(ctx, given, |ctx, item| Ok(ctx.string_value(item).is_some()))? {
            return named(ctx, given.clone(), false);
        }
        if all(ctx, given, |ctx, item| ctx.host.is_expression(item))? {
            return ctx.host.tuple_value(given);
        }
    }
    Err(NativeError::Core(Error::InvalidArgument(
        "The type of `symbols` must be one of the following: a str, Symbol/Expr or a sequence of one of these types"
            .into(),
    )))
}

/// The default `_generators` method. The loop belongs to the engine;
/// runtime dtype construction and overrides remain host operations.
pub fn runtime_generators(ctx: &Ctx<'_>, group: Value) -> Result<Value> {
    if let Some(group) = crate::free_groups::GROUP.retain(&group) {
        return Ok(Value::Tuple(group.generators()));
    }
    let symbols = ctx.host.free_group_symbols(&group)?;
    let iterator = ctx.host.iterator(&symbols)?;
    let mut generators = Vec::new();
    while let Some(symbol) = ctx.host.next_object(&iterator)? {
        let dtype = ctx.host.get_method(&group, "dtype")?;
        let array = Value::Tuple(crate::free_groups::generator_array(symbol));
        generators.push(ctx.host.call_object(&dtype, vec![array])?);
    }
    Ok(Value::Tuple(generators))
}
