//! Shared-table operations of `sympy.polys.matrices.dense` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{base, generator, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.matrices.dense";

/// `ddm_transpose(matrix: 'Sequence[Sequence[T]]') -> 'list[list[T]]'`
pub static DDM_TRANSPOSE: Op = Op::function(
    "ddm_transpose",
    "sympy.polys.matrices.dense.ddm_transpose",
    &[pos("matrix", Ty::Any)],
    Ty::Any,
    ddm_transpose,
)
.annotations(&[
    ("matrix", "Sequence[Sequence[T]]"),
    ("return", "list[list[T]]"),
])
.borrow_objects();

fn ddm_transpose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Capture outer list, map, inner list and zip in Source evaluation order.
    let outer = builtin(c, "list")?;
    let mapper = builtin(c, "map")?;
    let inner = builtin(c, "list")?;
    let zipper = builtin(c, "zip")?;
    let rows = base::star_items(c, &zipper, &a.value(0))?;
    let zipped = zip_values(c, &zipper, rows)?;
    let mapped = if matches!(mapper, Value::Builtin("map")) {
        let iterator = iter::of(c, &zipped)?;
        generator::generator(vec![inner, iterator], |c, locals| {
            let Some(item) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            list_value(c, &locals[0], item).map(Some)
        })
    } else {
        base::construct(c, &mapper, vec![inner, zipped], vec![])?
    };
    list_value(c, &outer, mapped)
}

/// `ddm_iadd(a: 'list[list[R]]', b: 'Sequence[Sequence[R]]') -> 'None'`
pub static DDM_IADD: Op = Op::function(
    "ddm_iadd",
    "sympy.polys.matrices.dense.ddm_iadd",
    &[pos("a", Ty::Expr), pos("b", Ty::Expr)],
    Ty::Any,
    ddm_iadd,
)
.annotations(&[
    ("a", "list[list[R]]"),
    ("b", "Sequence[Sequence[R]]"),
    ("return", "None"),
])
.borrow_objects();

fn ddm_iadd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    inplace_sum(c, &a.value(0), &a.value(1), false)
}

/// `ddm_isub(a: 'list[list[R]]', b: 'Sequence[Sequence[R]]') -> 'None'`
pub static DDM_ISUB: Op = Op::function(
    "ddm_isub",
    "sympy.polys.matrices.dense.ddm_isub",
    &[pos("a", Ty::Expr), pos("b", Ty::Expr)],
    Ty::Any,
    ddm_isub,
)
.annotations(&[
    ("a", "list[list[R]]"),
    ("b", "Sequence[Sequence[R]]"),
    ("return", "None"),
])
.borrow_objects();

fn ddm_isub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    inplace_sum(c, &a.value(0), &a.value(1), true)
}

/// `ddm_ineg(a: 'list[list[R]]') -> 'None'`
pub static DDM_INEG: Op = Op::function(
    "ddm_ineg",
    "sympy.polys.matrices.dense.ddm_ineg",
    &[pos("a", Ty::Expr)],
    Ty::Any,
    ddm_ineg,
)
.annotations(&[("a", "list[list[R]]"), ("return", "None")])
.borrow_objects();

fn ddm_ineg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    map_rows(c, &a.value(0), |c, item| crate::raw_ops::negate(c, item))
}

/// `ddm_imul(a: 'list[list[R]]', b: 'R') -> 'None'`
pub static DDM_IMUL: Op = Op::function(
    "ddm_imul",
    "sympy.polys.matrices.dense.ddm_imul",
    &[pos("a", Ty::Expr), pos("b", Ty::Expr)],
    Ty::Any,
    ddm_imul,
)
.annotations(&[("a", "list[list[R]]"), ("b", "R"), ("return", "None")])
.borrow_objects();

fn ddm_imul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    map_rows(c, &a.value(0), |c, item| {
        crate::raw_ops::binary(c, crate::Arith::Mul, item, &a.value(1))
    })
}

/// `ddm_irmul(a: 'list[list[R]]', b: 'R') -> 'None'`
pub static DDM_IRMUL: Op = Op::function(
    "ddm_irmul",
    "sympy.polys.matrices.dense.ddm_irmul",
    &[pos("a", Ty::Expr), pos("b", Ty::Expr)],
    Ty::Any,
    ddm_irmul,
)
.annotations(&[("a", "list[list[R]]"), ("b", "R"), ("return", "None")])
.borrow_objects();

fn ddm_irmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    map_rows(c, &a.value(0), |c, item| {
        crate::raw_ops::binary(c, crate::Arith::Mul, &a.value(1), item)
    })
}

fn builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn list_value(c: &Ctx<'_>, constructor: &Value, input: Value) -> Result<Value> {
    if matches!(constructor, Value::Builtin("list")) {
        Ok(Value::Shared(list::new(iter::items(c, &input)?).object()))
    } else {
        base::construct(c, constructor, vec![input], vec![])
    }
}
fn zip_values(c: &Ctx<'_>, constructor: &Value, values: Vec<Value>) -> Result<Value> {
    if !matches!(constructor, Value::Builtin("zip")) {
        return base::construct(c, constructor, values, vec![]);
    }
    let iterators = values
        .iter()
        .map(|v| iter::of(c, v))
        .collect::<Result<Vec<_>>>()?;
    Ok(generator::generator(iterators, |c, locals| {
        if locals.is_empty() {
            return Ok(None);
        }
        let mut row = vec![];
        for iterator in locals {
            let Some(item) = c.host.next_object(iterator)? else {
                return Ok(None);
            };
            row.push(item);
        }
        Ok(Some(Value::Tuple(row)))
    }))
}
fn enumerate_values(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let constructor = builtin(c, "enumerate")?;
    if !matches!(constructor, Value::Builtin("enumerate")) {
        return base::construct(c, &constructor, vec![value.clone()], vec![]);
    }
    let iterator = iter::of(c, value)?;
    Ok(generator::generator(
        vec![iterator, Value::int(0)],
        |c, locals| {
            let Some(item) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let index = locals[1].clone();
            locals[1] = crate::raw_ops::binary(c, crate::Arith::Add, &index, &Value::int(1))?;
            Ok(Some(Value::Tuple(vec![index, item])))
        },
    ))
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    // This existing fixed-count unpacker is generic; no DDM is projected.
    super::ddm_object10::unpack_shape(c, value)
}
fn inplace_sum(c: &Ctx<'_>, left: &Value, right: &Value, subtract: bool) -> Result<Value> {
    let zipper = builtin(c, "zip")?;
    let rows = zip_values(c, &zipper, vec![left.clone(), right.clone()])?;
    let rows = iter::of(c, &rows)?;
    // Python's loop bindings survive until the next successful assignment.
    let mut bindings = [Value::None, Value::None, Value::None, Value::None];
    while let Some(row) = c.host.next_object(&rows)? {
        let [left, right] = pair(c, &row)?;
        drop(row);
        bindings[0] = left;
        bindings[1] = right;
        let entries = enumerate_values(c, &bindings[1])?;
        let entries = iter::of(c, &entries)?;
        while let Some(entry) = c.host.next_object(&entries)? {
            let [index, item] = pair(c, &entry)?;
            drop(entry);
            bindings[2] = index;
            bindings[3] = item;
            let old = slot::get_item(c, &bindings[0], &bindings[2])?;
            let value = match c.host.inplace_operator(
                if subtract { "-" } else { "+" },
                &old,
                &bindings[3],
            )? {
                Some(value) => value,
                None => crate::raw_ops::binary(
                    c,
                    if subtract {
                        crate::Arith::Sub
                    } else {
                        crate::Arith::Add
                    },
                    &old,
                    &bindings[3],
                )?,
            };
            drop(old);
            slot::set_item(c, &bindings[0], bindings[2].clone(), value)?;
        }
    }
    Ok(Value::None)
}
fn map_rows(
    c: &Ctx<'_>,
    matrix: &Value,
    operation: impl Fn(&Ctx<'_>, &Value) -> Result<Value>,
) -> Result<Value> {
    let rows = iter::of(c, matrix)?;
    let mut bindings = [Value::None, Value::None, Value::None];
    while let Some(row) = c.host.next_object(&rows)? {
        bindings[0] = row;
        let entries = enumerate_values(c, &bindings[0])?;
        let entries = iter::of(c, &entries)?;
        while let Some(entry) = c.host.next_object(&entries)? {
            let [index, item] = pair(c, &entry)?;
            drop(entry);
            bindings[1] = index;
            bindings[2] = item;
            let value = operation(c, &bindings[2])?;
            slot::set_item(c, &bindings[0], bindings[1].clone(), value)?;
        }
    }
    Ok(Value::None)
}

crate::register_ops! {
    DDM_TRANSPOSE,
    DDM_IADD,
    DDM_ISUB,
    DDM_INEG,
    DDM_IMUL,
    DDM_IRMUL,
}
