//! Shared-table operations of `sympy.polys.matrices.dense` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::polys::{dense::coef_in, domainmatrix::dm_err, domains::dom};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{instance, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use std::sync::Arc;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::dense as dn;

fn read(c: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Vec<Vec<Coef>>> {
    iter::items(c, v)?
        .iter()
        .map(|row| {
            iter::items(c, row)?
                .iter()
                .map(|x| coef_in(c, x, k))
                .collect()
        })
        .collect()
}
fn rows(data: &[Vec<Coef>], k: &Dom) -> Value {
    Value::List(
        data.iter()
            .map(|row| Value::List(row.iter().map(|x| Value::element(k, x.clone())).collect()))
            .collect(),
    )
}
fn write(c: &Ctx<'_>, target: &Value, data: &[Vec<Coef>], k: &Dom) -> Result<()> {
    let base = instance::base(target)?.unwrap_or_else(|| target.clone());
    if let Some(state) = list::of(&base)
        && list::host(&state)?.is_none()
    {
        // Native list owners expose integer writes and list mutators, not
        // host slice assignment. Publish fresh mutable row owners, retaining
        // the outer list just as a full-slice assignment does in Python.
        let values = data
            .iter()
            .map(|row| {
                Value::Shared(
                    list::new(row.iter().map(|x| Value::element(k, x.clone())).collect()).object(),
                )
            })
            .collect::<Vec<_>>();
        list::clear(&state)?;
        for row in values {
            list::append(&state, row)?;
        }
        return Ok(());
    }
    let slice = Value::Slice(Arc::new(crate::slice::Slice {
        start: Value::None,
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    slot::set_item(c, target, slice, rows(data, k))
}
fn indices(xs: Vec<usize>) -> Value {
    Value::List(xs.into_iter().map(|i| Value::int_u64(i as u64)).collect())
}

/// `ddm_berk(M, K)`
pub static DDM_BERK: Op = Op::function(
    "ddm_berk",
    "sympy.polys.matrices.dense.ddm_berk",
    &[pos("M", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    ddm_berk,
)
.borrow_objects();

fn ddm_berk(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(c, &a.value(1))?;
    let result = dn::berk(&read(c, &a.value(0), &k)?, &k).map_err(dm_err)?;
    Ok(rows(&result, &k))
}

/// `ddm_idet(a, K)`
pub static DDM_IDET: Op = Op::function(
    "ddm_idet",
    "sympy.polys.matrices.dense.ddm_idet",
    &[pos("a", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    ddm_idet,
)
.borrow_objects();

fn ddm_idet(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(c, &a.value(1))?;
    let mut data = read(c, &a.value(0), &k)?;
    // The raw source assumes indexing is possible; reject out-of-range
    // layouts before entering the unchecked kernel (never unwind through C).
    if let Some(first) = data.first() {
        let n = first.len();
        if n == 0 || n > data.len() || data.iter().any(|r| r.len() < n) {
            return Err(bela_core::Error::Index("list index out of range".into()).into());
        }
    }
    let determinant = dn::idet(&mut data, &k).map_err(dm_err)?;
    write(c, &a.value(0), &data, &k)?;
    Ok(Value::element(&k, determinant))
}

/// `ddm_iinv(ainv, a, K)`
pub static DDM_IINV: Op = Op::function(
    "ddm_iinv",
    "sympy.polys.matrices.dense.ddm_iinv",
    &[pos("ainv", Ty::Any), pos("a", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    ddm_iinv,
)
.borrow_objects();

fn ddm_iinv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(c, &a.value(2))?;
    let inverse = dn::iinv(&read(c, &a.value(1), &k)?, &k).map_err(dm_err)?;
    if !inverse.is_empty() {
        write(c, &a.value(0), &inverse, &k)?;
    }
    Ok(Value::None)
}

/// `ddm_ilu_split(L, U, K)`
pub static DDM_ILU_SPLIT: Op = Op::function(
    "ddm_ilu_split",
    "sympy.polys.matrices.dense.ddm_ilu_split",
    &[pos("L", Ty::Any), pos("U", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    ddm_ilu_split,
)
.borrow_objects();

fn ddm_ilu_split(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(c, &a.value(2))?;
    let mut lower = read(c, &a.value(0), &k)?;
    let mut upper = read(c, &a.value(1), &k)?;
    let swaps = dn::ilu_split(&mut lower, &mut upper, &k).map_err(dm_err)?;
    write(c, &a.value(0), &lower, &k)?;
    write(c, &a.value(1), &upper, &k)?;
    Ok(Value::List(
        swaps
            .into_iter()
            .map(|(i, j)| Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]))
            .collect(),
    ))
}

/// `ddm_irref_den(a, K)`
pub static DDM_IRREF_DEN: Op = Op::function(
    "ddm_irref_den",
    "sympy.polys.matrices.dense.ddm_irref_den",
    &[pos("a", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    ddm_irref_den,
)
.borrow_objects();

fn ddm_irref_den(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = dom(c, &a.value(1))?;
    let mut data = read(c, &a.value(0), &k)?;
    let (denominator, pivots) = dn::irref_den(&mut data, &k).map_err(dm_err)?;
    write(c, &a.value(0), &data, &k)?;
    Ok(Value::Tuple(vec![
        Value::element(&k, denominator),
        indices(pivots),
    ]))
}

/// `add_columns(m, i, j, a, b, c, d)`
pub static ADD_COLUMNS: Op = Op::function(
    "add_columns",
    "sympy.polys.matrices.normalforms.add_columns",
    &[
        pos("m", Ty::Any),
        pos("i", Ty::Any),
        pos("j", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        pos("d", Ty::Any),
    ],
    Ty::Any,
    add_columns,
)
.borrow_objects();

fn add_columns(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let (i, j) = (a.value(1), a.value(2));
    while let Some(row) = c.host.next_object(&iterator)? {
        let e = slot::get_item(c, &row, &i)?;
        let mj = slot::get_item(c, &row, &j)?;
        let left = crate::raw_ops::binary(c, crate::Arith::Mul, &a.value(3), &e)?;
        let right = crate::raw_ops::binary(c, crate::Arith::Mul, &a.value(4), &mj)?;
        let value = crate::raw_ops::binary(c, crate::Arith::Add, &left, &right)?;
        slot::set_item(c, &row, i.clone(), value)?;
        // Read j again AFTER assignment: aliased columns observe the update.
        let mj = slot::get_item(c, &row, &j)?;
        let left = crate::raw_ops::binary(c, crate::Arith::Mul, &a.value(5), &e)?;
        let right = crate::raw_ops::binary(c, crate::Arith::Mul, &a.value(6), &mj)?;
        let value = crate::raw_ops::binary(c, crate::Arith::Add, &left, &right)?;
        slot::set_item(c, &row, j.clone(), value)?;
    }
    Ok(Value::None)
}

crate::register_ops! {
    DDM_BERK,
    DDM_IDET,
    DDM_IINV,
    DDM_ILU_SPLIT,
    DDM_IRREF_DEN,
    ADD_COLUMNS,
}
