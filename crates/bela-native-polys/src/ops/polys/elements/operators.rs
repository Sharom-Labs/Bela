//! Python's `a + b`, `a - b` and `a * b`, which SymPy's `Domain.add`,
//! `sub` and `mul` are (`return a + b`): whatever the arguments, not only
//! elements of the receiver (`QQ.add(1, 2)` is the `int` 3,
//! `ZZ.add(2.5, 1)` is 3.5).
//!
//! A host applies its own operators ([`Host::binary_operator`]: Python's
//! number protocol). Natively (C) the rule covers the values a native
//! caller has: Python's `int`/`bool`/`float` arithmetic, SymPy's for a
//! SymPy object with a number, another SymPy object, or a registered numeric
//! converter (MPQ/mpf/mpc), and a domain element's with an element of its own
//! type, an `int` (every element type takes one) or, for `RR`/`CC`, a `float`.
//! ExpressionDomain wrappers also accept sympifiable expression operands;
//! unsupported pairs retain Python's `TypeError`.
//!
//! [`Host::binary_operator`]: crate::Host::binary_operator

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use num_traits::ToPrimitive as _;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};

use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::value::Value;

pub use crate::Arith;

/// Polynomial policy stays here, not on the runtime-neutral token.
pub fn coef(op: Arith, d: &Dom, x: &Coef, y: &Coef) -> Coef {
    match op {
        Arith::Add => d.add(x, y),
        Arith::Sub => d.sub(x, y),
        Arith::Mul => d.mul(x, y),
    }
}

fn int(v: &Value) -> Option<BigInt> {
    match v {
        Value::Int(n) => Some(n.to_big()),
        Value::Bool(b) => Some(BigInt::from(u8::from(*b))),
        _ => None,
    }
}

/// Python's `float(n)` of an `int` operand of a float operation.
fn to_float(n: &BigInt) -> Result<f64> {
    match n.to_f64() {
        Some(f) if f.is_finite() => Ok(f),
        _ => Err(NativeError::Core(Error::Overflow(
            "int too large to convert to float".into(),
        ))),
    }
}

fn float(v: &Value) -> Result<Option<f64>> {
    Ok(match v {
        Value::Float(f) => Some(*f),
        v => match int(v) {
            Some(n) => Some(to_float(&n)?),
            None => None,
        },
    })
}

/// `a <op> b` with Python's semantics (see the module documentation).
pub fn binary(ctx: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    if let Some(v) = ctx.host.binary_operator(op.symbol(), a, b)? {
        return Ok(v);
    }
    if op == Arith::Mul {
        type ScalarProduct = fn(&Ctx<'_>, &Value, &Value, bool) -> Result<Option<Value>>;
        static OWNERS: std::sync::OnceLock<Vec<&'static ScalarProduct>> =
            std::sync::OnceLock::new();
        for scalar_product in
            OWNERS.get_or_init(|| crate::registry::services::<ScalarProduct>().collect())
        {
            if let Some(value) = scalar_product(ctx, a, b, true)? {
                return Ok(value);
            }
            if let Some(value) = scalar_product(ctx, b, a, false)? {
                return Ok(value);
            }
        }
    }
    if let (Some(x), Some(y)) = (int(a), int(b)) {
        let r = match op {
            Arith::Add => x + y,
            Arith::Sub => x - y,
            Arith::Mul => x * y,
        };
        return Ok(Value::Int(r.into()));
    }
    let numeric = |v: &Value| matches!(v, Value::Int(_) | Value::Bool(_) | Value::Float(_));
    if numeric(a) && numeric(b) {
        let (Some(x), Some(y)) = (float(a)?, float(b)?) else {
            unreachable!()
        };
        return Ok(Value::Float(match op {
            Arith::Add => x + y,
            Arith::Sub => x - y,
            Arith::Mul => x * y,
        }));
    }
    // Source numeric converters (PythonMPQ, mpf and mpc) participate in
    // SymPy's reflected expression slots. Polynomial/EX wrappers do not.
    let sympy = |v: &Value| {
        matches!(v, Value::Expr(_))
            || numeric(v)
            || (match &(v) {
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .is_some()
                        && {
                            let e = crate::models::transport::ELEM
                                .borrow(&__n16_payload_0)
                                .expect("checked descriptor");
                            matches!(e.dom, Dom::QQ | Dom::RR(_) | Dom::CC(_))
                        } =>
                {
                    let _ = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    true
                }
                _ => false,
            })
    };
    // With a symbolic left operand, its numeric slot takes precedence over
    // the modular element's reflected slot. Sympifying the element here uses
    // its nonnegative residue, not the domain's symmetric to_sympy view.
    let rhs_residue = if matches!(a, Value::Expr(_)) {
        elements::element_of(ctx, b)?.and_then(|(domain, value)| match (domain, value) {
            (Dom::FF(_), Coef::Mod(residue)) => Some(residue),
            _ => None,
        })
    } else {
        None
    };
    if (matches!(a, Value::Expr(_)) || matches!(b, Value::Expr(_)))
        && sympy(a)
        && (sympy(b) || rhs_residue.is_some())
    {
        let c = ctx.core;
        let x = ctx.sympify_expr(a)?;
        let y = match rhs_residue {
            Some(residue) => c.integer(bela_core::Integer::from_big(residue)),
            None => ctx.sympify_expr(b)?,
        };
        return Ok(Value::Expr(match op {
            Arith::Add => c.add([x, y])?,
            Arith::Sub => c.sub(&x, &y)?,
            Arith::Mul => c.mul([x, y])?,
        }));
    }
    if let Some(v) = elements_op(ctx, op, a, b)? {
        return Ok(v);
    }
    Err(NativeError::Core(Error::Type(format!(
        "unsupported operand type(s) for {}: '{}' and '{}'",
        op.symbol(),
        ctx.host.type_name(a),
        ctx.host.type_name(b)
    ))))
}

/// A domain element with an element of its own type, an `int`, or (`RR`,
/// `CC`) a `float`: the element type's arithmetic.
fn elements_op(ctx: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Option<Value>> {
    let (ea, eb) = (
        elements::element_of(ctx, a)?.filter(|_| !matches!(a, Value::Int(_))),
        elements::element_of(ctx, b)?.filter(|_| !matches!(b, Value::Int(_))),
    );
    // The source modular dtype accepts integral builtin/symbolic floats via
    // its ZZ converter, not just literal ints. Keep that conversion in FFDom.
    for (element, other, reversed) in [(&ea, b, false), (&eb, a, true)] {
        if let Some((d @ Dom::FF(field), value)) = element {
            let number = match other {
                Value::Float(n) => {
                    field.convert_number(&bela_polys::ff::ComparisonNumber::Float(*n))
                }
                Value::Expr(e)
                    if matches!(e.as_number(), Some(bela_core::number::Number::Float(_))) =>
                {
                    // Preserve arbitrary Float precision: do not narrow to f64.
                    match elements::convert(ctx, other, &Dom::ZZ) {
                        Ok(Coef::Int(number)) => Some(field.reduce(&number)),
                        _ => None,
                    }
                }
                _ => continue,
            };
            {
                let Some(number) = number else {
                    return Ok(None);
                };
                let other = Coef::Mod(number);
                let (x, y) = if reversed {
                    (&other, value)
                } else {
                    (value, &other)
                };
                return Ok(Some(Value::element(d, coef(op, d, x, y))));
            }
        }
    }
    let takes = |d: &Dom, v: &Value| {
        int(v).is_some()
            || (matches!(v, Value::Float(_)) && matches!(d, Dom::RR(_) | Dom::CC(_)))
            || (matches!(d, Dom::EX(_) | Dom::EXRAW(_))
                && matches!(v, Value::Expr(_) | Value::Float(_)))
    };
    let (d, x, y) = match (ea, eb) {
        (Some((d, x)), Some((_, y))) => {
            if !elements::of_type(ctx, &d, b)? {
                return Ok(None);
            }
            (d, x, y)
        }
        (Some((d, x)), None) if takes(&d, b) => {
            let y = elements::convert(ctx, b, &d)?;
            (d, x, y)
        }
        (None, Some((d, y))) if takes(&d, a) => {
            let x = elements::convert(ctx, a, &d)?;
            (d, x, y)
        }
        _ => return Ok(None),
    };
    Ok(Some(Value::element(&d, coef(op, &d, &x, &y))))
}
