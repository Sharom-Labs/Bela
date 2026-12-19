//! Shared-table operations of `sympy.polys.numberfields.utilities` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_algint_support9::negate;
use super::nf_algint_support9::{get, method, none, owned, set};
use crate::Arith;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, class, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::raw_ops::binary;
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `compute_up_through(self, e)`
pub static ALGINTPOWERS_COMPUTE_UP_THROUGH: Op = Op::method(
    "AlgIntPowers.compute_up_through",
    "sympy.polys.numberfields.utilities.AlgIntPowers.compute_up_through",
    "AlgIntPowers",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    algintpowers_compute_up_through,
)
.borrow_objects();

fn algintpowers_compute_up_through(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let exponent = a.value(1);
    let m = get(c, &this, "max_so_far")?;
    if c.host.compare("<=", &exponent, &m)? {
        return Ok(Value::None);
    }
    let n = get(c, &this, "n")?;
    let rows = get(c, &this, "powers_n_and_up")?;
    let coefficients = slot::get_item(c, &rows, &Value::int(0))?;
    let start = binary(c, Arith::Add, &m, &Value::int(1))?;
    let stop = binary(c, Arith::Add, &exponent, &Value::int(1))?;
    let index = |v: &Value| -> Result<i64> {
        c.host.index_integer(v)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
        })
    };
    for k in index(&start)?..index(&stop)? {
        let previous = binary(c, Arith::Sub, &Value::int(k - 1), &n)?;
        let previous_row = slot::get_item(c, &rows, &previous)?;
        let last = binary(c, Arith::Sub, &n, &Value::int(1))?;
        let leading = slot::get_item(c, &previous_row, &last)?;
        // r.append is looked up before its argument expression runs. Each scalar
        // operation is the existing raw arithmetic kernel; only caller-owned cache
        // storage and source callback sequencing live here.
        attr::call_lazy(c, &rows, "append", || {
            let first = slot::get_item(c, &coefficients, &Value::int(0))?;
            let mut row = vec![remainder(
                c,
                &binary(c, Arith::Mul, &first, &leading)?,
                &this,
            )?];
            for i in 1..index(&n)? {
                let old =
                    slot::get_item(c, &rows, &binary(c, Arith::Sub, &Value::int(k - 1), &n)?)?;
                let old = slot::get_item(c, &old, &Value::int(i - 1))?;
                let coefficient = slot::get_item(c, &coefficients, &Value::int(i))?;
                let product = binary(c, Arith::Mul, &coefficient, &leading)?;
                row.push(remainder(
                    c,
                    &binary(c, Arith::Add, &old, &product)?,
                    &this,
                )?);
            }
            Ok(vec![owned(row)])
        })?;
    }
    set(c, &this, "max_so_far", exponent)?;
    Ok(Value::None)
}

/// `get(self, e)`
pub static ALGINTPOWERS_GET: Op = Op::method(
    "AlgIntPowers.get",
    "sympy.polys.numberfields.utilities.AlgIntPowers.get",
    "AlgIntPowers",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    algintpowers_get,
)
.borrow_objects();

fn algintpowers_get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let exponent = a.value(1);
    let n = get(c, &this, "n")?;
    if c.host.compare("<", &exponent, &Value::int(0))? {
        return Err(Error::InvalidArgument("Exponent must be non-negative.".into()).into());
    }
    if c.host.compare("<", &exponent, &n)? {
        let size = c.host.index_integer(&n)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
        let mut row = vec![];
        for i in 0..size {
            row.push(Value::int(i64::from(c.host.eq(&Value::int(i), &exponent)?)));
        }
        return Ok(owned(row));
    }
    method(c, &this, "compute_up_through", vec![exponent.clone()])?;
    let rows = get(c, &this, "powers_n_and_up")?;
    slot::get_item(c, &rows, &binary(c, Arith::Sub, &exponent, &n)?)
}

/// `red(self, exp)`
pub static ALGINTPOWERS_RED: Op = Op::method(
    "AlgIntPowers.red",
    "sympy.polys.numberfields.utilities.AlgIntPowers.red",
    "AlgIntPowers",
    &[pos("self", Ty::Any), pos("exp", Ty::Any)],
    Ty::Any,
    algintpowers_red,
)
.borrow_objects();

fn algintpowers_red(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let exp = a.value(1);
    if none(c, &get(c, &this, "modulus")?) {
        Ok(exp)
    } else {
        remainder(c, &exp, &get(c, &this, "modulus")?)
    }
}

crate::register_ops! {
    ALGINTPOWERS_COMPUTE_UP_THROUGH,
    ALGINTPOWERS_GET,
    ALGINTPOWERS_RED,
    ALGINTPOWERS_INIT,
    ALGINTPOWERS_RMOD,
    ALGINTPOWERS_GETITEM,
}

/// `__init__(self, T, modulus=None)`
pub static ALGINTPOWERS_INIT: Op = Op::method(
    "AlgIntPowers.__init__",
    "sympy.polys.numberfields.utilities.AlgIntPowers.__init__",
    "AlgIntPowers",
    &[
        pos("self", Ty::Any),
        pos("T", Ty::Any),
        opt("modulus", Ty::Any, Lit::None),
    ],
    Ty::Any,
    algintpowers_init,
)
.borrow_objects();

fn algintpowers_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let t = a.value(1);
    set(c, &this, "T", t.clone())?;
    set(c, &this, "modulus", a.value(2))?;
    let degree = method(c, &t, "degree", vec![])?;
    set(c, &this, "n", degree)?;
    let rep = get(c, &t, "rep")?;
    let coefficients = method(c, &rep, "to_list", vec![])?;
    let reversed = crate::object::iter::reversed(c, &coefficients)?;
    let mut row = vec![];
    while let Some(coefficient) = c.host.next_object(&reversed)? {
        row.push(remainder(c, &negate(c, &coefficient)?, &this)?);
    }
    row.pop();
    set(c, &this, "powers_n_and_up", owned(vec![owned(row)]))?;
    let n = get(c, &this, "n")?;
    set(c, &this, "max_so_far", n)?;
    Ok(Value::None)
}

/// `__rmod__(self, other)`
pub static ALGINTPOWERS_RMOD: Op = Op::method(
    "AlgIntPowers.__rmod__",
    "sympy.polys.numberfields.utilities.AlgIntPowers.__rmod__",
    "AlgIntPowers",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    algintpowers_rmod,
)
.borrow_objects();

fn algintpowers_rmod(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(c, &a.value(0), "red", vec![a.value(1)])
}

/// `__getitem__(self, item)`
pub static ALGINTPOWERS_GETITEM: Op = Op::method(
    "AlgIntPowers.__getitem__",
    "sympy.polys.numberfields.utilities.AlgIntPowers.__getitem__",
    "AlgIntPowers",
    &[pos("self", Ty::Any), pos("item", Ty::Any)],
    Ty::Any,
    algintpowers_getitem,
)
.borrow_objects();

fn algintpowers_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(c, &a.value(0), "get", vec![a.value(1)])
}

pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.polys.numberfields.utilities.AlgIntPowers",
    name: "AlgIntPowers",
    module: "sympy.polys.numberfields.utilities",
    properties: &[],
    methods: &[
        &ALGINTPOWERS_COMPUTE_UP_THROUGH,
        &ALGINTPOWERS_GET,
        &ALGINTPOWERS_RED,
        &ALGINTPOWERS_INIT,
        &ALGINTPOWERS_RMOD,
        &ALGINTPOWERS_GETITEM,
    ],
};
crate::register_classes! {CLASS,}

fn remainder(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(result) = crate::object::slot::binary(c, "%", a, b)? {
        return Ok(result);
    }
    crate::raw_ops::remainder(c, a, b)
}
