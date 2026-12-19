//! Methods of the small classes of `sympy.combinatorics`:
//! `IntegerPartition`, `Partition` and `GrayCode`. Their objects are the
//! host's; the kernels compute on the integers they hold.

use num_bigint::BigInt;
use bela_combinatorics::{graycode as gc, partitions as pt};

use super::support::*;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

macro_rules! method {
    ($id:ident, $class:literal, $module:literal, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.combinatorics.", $module, ".", $class, ".", $name),
            $class,
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            $k,
        );
    };
}

/// The class named `name` among the bases of `cls` (SymPy builds results
/// with the base class by name); `cls` itself when it has none.
pub fn base_class(ctx: &Ctx<'_>, cls: &Value, name: &str) -> Value {
    let bases = ctx
        .host
        .get_attr(cls, "__mro__")
        .and_then(|mro| items(ctx, &mro))
        .unwrap_or_default();
    bases
        .into_iter()
        .rev()
        .find(|c| ctx.host.func_name(c) == name)
        .unwrap_or_else(|| cls.clone())
}

/// The class named `name` of the receiver `this`.
pub fn class_named(ctx: &Ctx<'_>, this: &Value, name: &str) -> Result<Value> {
    Ok(base_class(ctx, &ctx.host.class_of(this)?, name))
}

// ---- IntegerPartition ----

/// The integer and the parts of an `IntegerPartition`.
fn partition(ctx: &Ctx<'_>, this: &Value) -> Result<(i64, Vec<i64>)> {
    Ok((
        py_i64(ctx, &ctx.host.get_attr(this, "integer")?)?,
        i64_list(ctx, &ctx.host.get_attr(this, "partition")?)?,
    ))
}

fn lex_step(ctx: &Ctx<'_>, this: &Value, step: fn(&[i64], i64) -> Vec<i64>) -> Result<Value> {
    let (integer, parts) = partition(ctx, this)?;
    let next = step(&parts, integer);
    super::objects::call_class(
        ctx,
        &class_named(ctx, this, "IntegerPartition")?,
        vec![
            Value::int(integer),
            Value::List(next.into_iter().map(Value::int).collect()),
        ],
    )
}

method!(
    PREV_LEX,
    "IntegerPartition",
    "partitions",
    "prev_lex",
    [],
    |ctx, a| lex_step(ctx, &a.value(0), pt::prev_lex)
);

method!(
    NEXT_LEX,
    "IntegerPartition",
    "partitions",
    "next_lex",
    [],
    |ctx, a| lex_step(ctx, &a.value(0), pt::next_lex)
);

method!(
    AS_DICT,
    "IntegerPartition",
    "partitions",
    "as_dict",
    [],
    |ctx, a| {
        let (_, parts) = partition(ctx, &a.value(0))?;
        Ok(Value::Dict(
            pt::group(&parts)
                .into_iter()
                .map(|(part, count)| (Value::int(part), Value::int(count)))
                .collect(),
        ))
    }
);

method!(
    AS_FERRERS,
    "IntegerPartition",
    "partitions",
    "as_ferrers",
    [opt("char", Ty::Any, Lit::Str("#"))],
    |ctx, a| {
        let (_, parts) = partition(ctx, &a.value(0))?;
        let Some(c) = text(ctx, &a.value(1)) else {
            return Err(type_error("can't multiply sequence by non-int"));
        };
        let rows: Vec<String> = parts.iter().map(|&n| c.repeat(n.max(0) as usize)).collect();
        Ok(Value::str(&rows.join("\n")))
    }
);

// ---- Partition ----

pub static FROM_RGS: Op = Op::method(
    "Partition.from_rgs",
    "sympy.combinatorics.partitions.Partition.from_rgs",
    "Partition",
    &[
        pos("self", Ty::Any),
        pos("rgs", Ty::Any),
        pos("elements", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let rgs = i64_list(ctx, &a.value(1))?;
        let elements = items(ctx, &a.value(2))?;
        if rgs.len() != elements.len() {
            return Err(value_error("mismatch in rgs and element lengths"));
        }
        let blocks = pt::blocks_from_rgs(&rgs, elements.len()).map_err(cerr)?;
        let blocks = blocks
            .into_iter()
            .map(|b| Value::List(b.into_iter().map(|j| elements[j].clone()).collect()))
            .collect();
        super::objects::call_class(ctx, &base_class(ctx, &a.value(0), "Partition"), blocks)
    },
)
.classmethod();

// ---- GrayCode ----

pub static GRAY_UNRANK: Op = Op::method(
    "GrayCode.unrank",
    "sympy.combinatorics.graycode.GrayCode.unrank",
    "GrayCode",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Any),
        pos("rank", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let n = py_usize(ctx, &a.value(1))?;
        let rank = py_int(ctx, &a.value(2))?;
        Ok(Value::str(&gc::unrank(n, &rank)))
    },
)
.classmethod();

method!(
    GRAY_NEXT,
    "GrayCode",
    "graycode",
    "next",
    [opt("delta", Ty::Any, Lit::Int(1))],
    |ctx, a| {
        let this = a.value(0);
        let n = ctx.host.get_attr(&this, "n")?;
        let selections = BigInt::from(1) << py_usize(ctx, &n)?;
        let rank = py_int(ctx, &ctx.host.get_attr(&this, "rank")?)? + py_int(ctx, &a.value(1))?;
        let rank = ((rank % &selections) + &selections) % &selections;
        // The code's position is state of the host's object, not of its
        // expression node: the host builds it and its identity is kept.
        let cls = class_named(ctx, &this, "GrayCode")?;
        if matches!(&cls, Value::Class(name) if &**name == "GrayCode") {
            return super::objects::at_rank(ctx, vec![n, big(rank)]);
        }
        ctx.host
            .call_object(&ctx.host.get_method(&cls, "_at_rank")?, vec![n, big(rank)])
    }
);
