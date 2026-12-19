//! The element classes' own methods (`GaussianElement.parent`,
//! `ModularInteger.invert`, ...) and `ZZ_I.normalize`.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::{Signed as _, Zero as _};
use bela_core::{Error, Integer};
use bela_polys::domain::{Coef, Dom};

use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;

use super::super::domains::perr;
use super::{SELF, out, this};

pub static GAUSSIAN_NORMALIZE: Op = Op::method(
    "GaussianIntegerRing.normalize",
    "sympy.polys.domains.gaussiandomains.GaussianIntegerRing.normalize",
    "GaussianIntegerRing",
    &[SELF, pos("d", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    normalize,
);

/// `ZZ_I.normalize(d, *args)`: `d` (and `args`) times the canonical unit
/// of `d`.
fn normalize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = this(ctx, a)?;
    let x = elements::elem(ctx, &a.value(1), &k)?;
    let unit = k.canonical_unit(&x);
    let d = out(&k, k.mul(&x, &unit));
    if a.varargs.is_empty() {
        return Ok(d);
    }
    let mut items = vec![d];
    for v in &a.varargs {
        items.push(out(&k, k.mul(&elements::elem(ctx, v, &k)?, &unit)));
    }
    Ok(Value::Tuple(items))
}

/// `element!(STAT, "module", "Class", "name", kernel)`: a method of an
/// element class, taking only the element.
macro_rules! element {
    ($stat:ident, $module:literal, $class:literal, $name:literal, $kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.domains.", $module, ".", $class, ".", $name),
            $class,
            &[SELF],
            Ty::Any,
            $kernel,
        );
    };
}

element!(
    GAUSSIAN_PARENT,
    "gaussiandomains",
    "GaussianElement",
    "parent",
    parent
);
element!(
    GAUSSIAN_QUADRANT,
    "gaussiandomains",
    "GaussianElement",
    "quadrant",
    quadrant
);
element!(
    MODULAR_PARENT,
    "modularinteger",
    "ModularInteger",
    "parent",
    parent
);
element!(
    MODULAR_MODULUS,
    "modularinteger",
    "ModularInteger",
    "modulus",
    modulus
);
element!(
    MODULAR_TO_INT,
    "modularinteger",
    "ModularInteger",
    "to_int",
    to_int
);
element!(
    MODULAR_INVERT,
    "modularinteger",
    "ModularInteger",
    "invert",
    invert
);

/// The receiver element and its domain.
fn receiver(ctx: &Ctx<'_>, a: &Args) -> Result<(Dom, Coef)> {
    let v = a.value(0);
    elements::element_of(ctx, &v)?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "expected a domain element, got {}",
            ctx.host.type_name(&v)
        )))
    })
}

fn wrong_element(ctx: &Ctx<'_>, a: &Args, name: &str) -> NativeError {
    NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        ctx.host.type_name(&a.value(0))
    )))
}

/// `a.parent()`: the element's domain.
fn parent(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Domain(receiver(ctx, a)?.0))
}

/// `a.quadrant()` of a Gaussian element: the quadrant index 0-3 (0 for
/// 0).
fn quadrant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The signs of the real and imaginary parts.
    let (x, y): (i8, i8) = match receiver(ctx, a)?.1 {
        Coef::GInt(g) => (
            sign(g.0.is_positive(), g.0.is_zero()),
            sign(g.1.is_positive(), g.1.is_zero()),
        ),
        Coef::GRat(g) => (
            sign(g.0.is_positive(), g.0.is_zero()),
            sign(g.1.is_positive(), g.1.is_zero()),
        ),
        _ => return Err(wrong_element(ctx, a, "quadrant")),
    };
    let q = if y > 0 {
        if x > 0 { 0 } else { 1 }
    } else if y < 0 {
        if x < 0 { 2 } else { 3 }
    } else if x >= 0 {
        0
    } else {
        2
    };
    Ok(Value::int(q))
}

fn sign(positive: bool, zero: bool) -> i8 {
    if zero {
        0
    } else if positive {
        1
    } else {
        -1
    }
}

/// `a.modulus()` of a modular integer.
fn modulus(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    match receiver(ctx, a)?.0 {
        Dom::FF(f) => Ok(Value::Int(Integer::from(f.p.clone()))),
        _ => Err(wrong_element(ctx, a, "modulus")),
    }
}

/// `a.to_int()` of a modular integer: the symmetric (or nonnegative)
/// representative.
fn to_int(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    match receiver(ctx, a)? {
        (Dom::FF(f), Coef::Mod(v)) => Ok(Value::Int(Integer::from(f.to_int(&v)))),
        _ => Err(wrong_element(ctx, a, "to_int")),
    }
}

/// `a.invert()` of a modular integer.
fn invert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    match receiver(ctx, a)? {
        (Dom::FF(f), Coef::Mod(v)) => {
            let inverse = f.inv(&v).map_err(perr)?;
            Ok(out(&Dom::FF(f), Coef::Mod(inverse)))
        }
        _ => Err(wrong_element(ctx, a, "invert")),
    }
}
