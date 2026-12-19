//! Shared-table operations of `sympy.polys.polyutils` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `__pow__(self, e, modulo=None)`
pub static INTEGERPOWERABLE_POW: Op = Op::method(
    "IntegerPowerable.__pow__",
    "sympy.polys.polyutils.IntegerPowerable.__pow__",
    "IntegerPowerable",
    &[
        pos("self", Ty::Any),
        pos("e", Ty::Any),
        opt("modulo", Ty::Any, Lit::None),
    ],
    Ty::Any,
    integerpowerable_pow,
)
.borrow_objects();

fn integerpowerable_pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let exponent = a.value(1);
    let modulo = a.value(2);
    if c.host.compare("<", &exponent, &Value::int(2))? {
        let result = if c.host.eq(&exponent, &Value::int(1))? {
            crate::object::attr::call(c, &this, "_first_power", vec![])
        } else if c.host.eq(&exponent, &Value::int(0))? {
            crate::object::attr::call(c, &this, "_zeroth_power", vec![])
        } else {
            crate::object::attr::call_kw(
                c,
                &this,
                "_negative_power",
                vec![exponent],
                vec![("modulo".into(), modulo)],
            )
        };
        return match result {
            Err(e) if c.host.is_notimplemented_error(&e) => Ok(Value::NotImplemented),
            result => result,
        };
    }
    let binary = c.host.index_integer(&exponent)?.to_big().to_str_radix(2);
    if binary.starts_with('-') {
        return Err(
            Error::InvalidArgument("invalid literal for int() with base 10: 'b'".into()).into(),
        );
    }
    let bits = binary.chars().rev().map(|c| c == '1').collect::<Vec<_>>();
    let mut power = this;
    let mut result = None;
    for (i, bit) in bits.iter().enumerate() {
        if *bit {
            result = Some(match result {
                None => power.clone(),
                Some(value) => {
                    let mut value = inplace_multiply(c, &value, &power)?;
                    if !(modulo.is_none() || c.host.same_object(&modulo, &Value::None)) {
                        value = inplace_remainder(c, &value, &modulo)?;
                    }
                    value
                }
            });
        }
        if i + 1 < bits.len() {
            power = inplace_multiply(c, &power, &power)?;
            if !(modulo.is_none() || c.host.same_object(&modulo, &Value::None)) {
                power = inplace_remainder(c, &power, &modulo)?;
            }
        }
    }
    result.ok_or_else(|| {
        Error::UnboundLocal(
            "cannot access local variable 'r' where it is not associated with a value".into(),
        )
        .into()
    })
}

/// `_negative_power(self, e, modulo=None)`
pub static INTEGERPOWERABLE_NEGATIVE_POWER: Op = Op::method(
    "IntegerPowerable._negative_power",
    "sympy.polys.polyutils.IntegerPowerable._negative_power",
    "IntegerPowerable",
    &[
        pos("self", Ty::Any),
        pos("e", Ty::Any),
        opt("modulo", Ty::Any, Lit::None),
    ],
    Ty::Any,
    integerpowerable_negative_power,
)
.borrow_objects();

fn integerpowerable_negative_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Err(Error::NotImplemented(String::new()).into())
}

/// `_zeroth_power(self)`
pub static INTEGERPOWERABLE_ZEROTH_POWER: Op = Op::method(
    "IntegerPowerable._zeroth_power",
    "sympy.polys.polyutils.IntegerPowerable._zeroth_power",
    "IntegerPowerable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    integerpowerable_zeroth_power,
)
.borrow_objects();

fn integerpowerable_zeroth_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Err(Error::NotImplemented(String::new()).into())
}

/// `_first_power(self)`
pub static INTEGERPOWERABLE_FIRST_POWER: Op = Op::method(
    "IntegerPowerable._first_power",
    "sympy.polys.polyutils.IntegerPowerable._first_power",
    "IntegerPowerable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    integerpowerable_first_power,
)
.borrow_objects();

fn integerpowerable_first_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Err(Error::NotImplemented(String::new()).into())
}

crate::register_ops! {
    INTEGERPOWERABLE_POW,
    INTEGERPOWERABLE_NEGATIVE_POWER,
    INTEGERPOWERABLE_ZEROTH_POWER,
    INTEGERPOWERABLE_FIRST_POWER,
}

pub static CLASS: crate::object::class::ClassSpec = crate::object::class::ClassSpec {
    key: "sympy.polys.polyutils.IntegerPowerable",
    name: "IntegerPowerable",
    module: "sympy.polys.polyutils",
    properties: &[],
    methods: &[
        &INTEGERPOWERABLE_POW,
        &INTEGERPOWERABLE_NEGATIVE_POWER,
        &INTEGERPOWERABLE_ZEROTH_POWER,
        &INTEGERPOWERABLE_FIRST_POWER,
    ],
};
crate::register_classes! {CLASS,}

static SHAPE: crate::object::class::Shape = crate::object::class::Shape {
    class: &CLASS,
    layout: crate::object::class::Layout::Dict,
    mro: &[],
};
crate::register_shapes! {SHAPE,}

fn inplace_multiply(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    match c.host.inplace_operator("*", a, b)? {
        Some(value) => Ok(value),
        None => crate::raw_ops::binary(c, crate::Arith::Mul, a, b),
    }
}
fn inplace_remainder(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    match c.host.inplace_operator("%", a, b)? {
        Some(value) => Ok(value),
        None => crate::raw_ops::remainder(c, a, b),
    }
}
