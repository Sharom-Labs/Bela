//! Puiseux slot policy shared by the Python views and standalone C operations.
//!
//! The Python slots borrow their immutable engine polynomial directly. The table
//! kernels decode the same owned value, then call these exact helpers. Neither
//! path holds a shared-state lock across a runtime protocol call.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::ops::polys::{
    dense::{coef_in, perr},
    ring_series::PuiseuxValue,
};
use crate::{
    Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::{ToPrimitive, Zero};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    puiseux::{PuiseuxPoly, Q},
};

#[derive(Clone, Copy)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
}
impl Binary {
    fn verb(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Multiply => "multiply",
            Self::Divide => "divide",
        }
    }
}
fn integer(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(matches!(
        c.host.numeric_payload(v)?,
        Some(Value::Int(_) | Value::Bool(_))
    ))
}
fn ground(c: &Ctx<'_>, f: &PuiseuxPoly, other: &Value) -> Result<Option<Coef>> {
    if integer(c, other)? {
        let n = c.host.index_integer(other)?.to_big();
        return f
            .ring
            .dom
            .convert_from(
                &Coef::Rat(num_rational::BigRational::from_integer(n)),
                &Dom::QQ,
            )
            .map(Some)
            .map_err(perr);
    }
    let domain = Value::Domain(f.ring.dom.clone());
    let accepts = c
        .host
        .call_method(&domain, "of_type", vec![other.clone()], vec![])?;
    if c.host.truthy(&accepts)? {
        Ok(Some(coef_in(c, other, &f.ring.dom)?))
    } else {
        Ok(None)
    }
}
fn operand(c: &Ctx<'_>, f: &PuiseuxPoly, other: &Value, op: Binary) -> Result<Option<PuiseuxPoly>> {
    if let Some(other) = owned(c, other)? {
        if other.p.ring.symbols != f.ring.symbols || other.p.ring.dom != f.ring.dom {
            return Err(Error::InvalidArgument(format!(
                "Cannot {} Puiseux polynomials from different rings",
                op.verb()
            ))
            .into());
        }
        return Ok(Some(other.p.clone()));
    }
    Ok(ground(c, f, other)?.map(|a| PuiseuxPoly::ground(&f.ring, a)))
}
/// A missing result means the runtime's NotImplemented, never a conversion error.
pub fn binary(
    c: &Ctx<'_>,
    f: &PuiseuxPoly,
    other: &Value,
    op: Binary,
    reverse: bool,
) -> Result<Option<PuiseuxPoly>> {
    if reverse {
        let Some(a) = ground(c, f, other)? else {
            return Ok(None);
        };
        return Ok(Some(match op {
            Binary::Add => f.add(&PuiseuxPoly::ground(&f.ring, a)),
            Binary::Subtract => PuiseuxPoly::ground(&f.ring, a).sub(f),
            Binary::Multiply => f.mul_ground(&a),
            Binary::Divide => f.inv().map_err(perr)?.mul_ground(&a),
        }));
    }
    if matches!(op, Binary::Divide) {
        if let Some(other) = owned(c, other)? {
            if other.p.ring.symbols != f.ring.symbols || other.p.ring.dom != f.ring.dom {
                return Err(Error::InvalidArgument(
                    "Cannot divide Puiseux polynomials from different rings".into(),
                )
                .into());
            }
            return Ok(Some(f.mul(&other.p.inv().map_err(perr)?)));
        }
        if integer(c, other)? {
            // QQ(1, other), including its checked-constructor exception.
            // This is rational construction, not ground-domain division (the
            // distinction matters for ZZ and finite fields).
            let denominator = c.host.index_integer(other)?.to_big();
            if denominator.is_zero() {
                return Err(Error::ZeroDivision("Zero divisor 1/0".into()).into());
            }
            let reciprocal = Coef::Rat(num_rational::BigRational::new(1.into(), denominator));
            let a = f
                .ring
                .dom
                .convert_from(&reciprocal, &Dom::QQ)
                .map_err(perr)?;
            return Ok(Some(f.mul_ground(&a)));
        }
        return ground(c, f, other)?
            .map(|a| f.quo_ground(&a).map_err(perr))
            .transpose();
    }
    Ok(operand(c, f, other, op)?.map(|other| match op {
        Binary::Add => f.add(&other),
        Binary::Subtract => f.sub(&other),
        Binary::Multiply => f.mul(&other),
        Binary::Divide => unreachable!(),
    }))
}
fn i64_index(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.host
        .index_integer(v)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn rational_data(c: &Ctx<'_>, v: &Value) -> Result<Option<num_rational::BigRational>> {
    let data = if matches!(v, Value::Foreign(_)) {
        // Inspect actual type identities, not an arbitrary operand's fields.
        // The zero here is a representation exemplar, not a numeric coercion.
        let exemplar = Value::element(
            &Dom::QQ,
            Coef::Rat(num_rational::BigRational::from_integer(0.into())),
        );
        let actual = c.host.class_of(v)?;
        let canonical = c.host.class_of(&exemplar)?;
        if !c.host.subclass_of(&actual, &canonical)? {
            return Ok(None);
        }
        c.host.domain_element(v)?
    } else {
        crate::elements::element_of(c, v)?
    };
    Ok(match data {
        Some((Dom::QQ, Coef::Rat(q))) => Some(q),
        _ => None,
    })
}
/// The exponent decoder retains the old eager pair-of-getattrs order.
pub fn rational(c: &Ctx<'_>, v: &Value) -> Result<Q> {
    if let Ok(n) = i64_index(c, v) {
        return Ok(Q::from_integer(n));
    }
    if let Some(q) = rational_data(c, v)? {
        let large = || Error::InvalidArgument("exponent too large".into());
        return Ok(Q::new(
            q.numer().to_i64().ok_or_else(large)?,
            q.denom().to_i64().ok_or_else(large)?,
        ));
    }
    for (a, b) in [("p", "q"), ("numerator", "denominator")] {
        let a = c.host.get_attr(v, a);
        let b = c.host.get_attr(v, b);
        if let (Ok(a), Ok(b)) = (a, b) {
            return Ok(Q::new(i64_index(c, &a)?, i64_index(c, &b)?));
        }
    }
    Err(Error::Type(format!(
        "expected a rational exponent, got {}",
        c.host.repr(v)?
    ))
    .into())
}
pub fn power(
    c: &Ctx<'_>,
    f: &PuiseuxPoly,
    exponent: &Value,
    modulus: &Value,
) -> Result<Option<PuiseuxPoly>> {
    if !modulus.is_none() {
        return Err(
            Error::Type("Puiseux polynomial powers do not support a modulus".into()).into(),
        );
    }
    if integer(c, exponent)? {
        return Ok(Some(f.pow_int(i64_index(c, exponent)?).map_err(perr)?));
    }
    if rational_data(c, exponent)?.is_some() {
        return Ok(Some(f.pow_rational(rational(c, exponent)?).map_err(perr)?));
    }
    Ok(None)
}
pub fn equal(c: &Ctx<'_>, f: &PuiseuxPoly, other: &Value) -> Result<Option<bool>> {
    if let Some(other) = owned(c, other)? {
        return Ok(Some(other.p == *f));
    }
    let Some(poly) = f.to_poly() else {
        return Ok(None);
    };
    let value = Value::element(&Dom::Poly(poly.ring.clone()), Coef::Poly(Arc::new(poly)));
    super::slim_po3_sparse::equal_protocol(c, &value, other).map(Some)
}
pub fn format(c: &Ctx<'_>, p: &PuiseuxPoly) -> Result<String> {
    let symbols = p
        .ring
        .symbols
        .iter()
        .map(|g| g.0.name())
        .collect::<Vec<_>>();
    let k = &p.ring.dom;
    let mut parts = vec![];
    for (monomial, coefficient) in p.terms.iter() {
        let factors = symbols
            .iter()
            .zip(monomial)
            .filter(|(_, e)| **e != Q::from_integer(0))
            .map(|(symbol, exponent)| {
                if *exponent == Q::from_integer(1) {
                    symbol.clone()
                } else if exponent.is_integer() && *exponent.numer() >= 0 {
                    format!("{symbol}**{}", exponent.numer())
                } else if exponent.is_integer() {
                    format!("{symbol}**({})", exponent.numer())
                } else {
                    format!("{symbol}**({}/{})", exponent.numer(), exponent.denom())
                }
            })
            .collect::<Vec<_>>()
            .join("*");
        if k.is_one(coefficient) {
            parts.push(if factors.is_empty() {
                "1".into()
            } else {
                factors
            });
        } else {
            let text = c.host.to_str(&Value::element(k, coefficient.clone()))?;
            parts.push(if factors.is_empty() {
                text
            } else {
                format!("{text}*{factors}")
            });
        }
    }
    Ok(parts.join(" + "))
}
fn owned(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<PuiseuxValue>>> {
    if let Some(source) = super::slim_po3_puiseux_state::snapshot(c, value)? {
        return Ok(Some(Arc::new(source)));
    }
    c.host.puiseux_value(value)
}
fn receiver(c: &Ctx<'_>, v: &Value) -> Result<Arc<PuiseuxValue>> {
    owned(c, v)?.ok_or_else(|| Error::Type("expected a PuiseuxPoly".into()).into())
}
fn output(
    c: &Ctx<'_>,
    receiver: &Value,
    f: &PuiseuxValue,
    p: Option<PuiseuxPoly>,
) -> Result<Value> {
    let Some(p) = p else {
        return Ok(Value::NotImplemented);
    };
    if super::slim_po3_publish::source_instance(c, receiver)? {
        super::slim_po3_publish::puiseux_like(c, receiver, &p)
    } else {
        Ok(Value::Puiseux(Arc::new(PuiseuxValue {
            p,
            source: f.source.clone(),
        })))
    }
}
macro_rules! binary_op {
    ($id:ident, $name:literal, $source:literal, $op:ident, $reverse:expr) => {
        pub static $id: Op = Op::method(
            concat!("PuiseuxPoly.", $source),
            concat!("sympy.polys.puiseux.PuiseuxPoly.", $source),
            "PuiseuxPoly",
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            Ty::Any,
            |c, a| {
                let f = receiver(c, &a.value(0))?;
                output(
                    c,
                    &a.value(0),
                    &f,
                    binary(c, &f.p, &a.value(1), Binary::$op, $reverse)?,
                )
            },
        )
        .borrow_objects();
    };
}
binary_op!(ADD, "_slim_po3_puiseux_add", "__add__", Add, false);
binary_op!(RADD, "_slim_po3_puiseux_radd", "__radd__", Add, true);
binary_op!(SUB, "_slim_po3_puiseux_sub", "__sub__", Subtract, false);
binary_op!(RSUB, "_slim_po3_puiseux_rsub", "__rsub__", Subtract, true);
binary_op!(MUL, "_slim_po3_puiseux_mul", "__mul__", Multiply, false);
binary_op!(RMUL, "_slim_po3_puiseux_rmul", "__rmul__", Multiply, true);
binary_op!(DIV, "_slim_po3_puiseux_div", "__truediv__", Divide, false);
binary_op!(RDIV, "_slim_po3_puiseux_rdiv", "__rtruediv__", Divide, true);
pub static POWER: Op = Op::method(
    "PuiseuxPoly.__pow__",
    "sympy.polys.puiseux.PuiseuxPoly.__pow__",
    "PuiseuxPoly",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("_modulo", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let f = receiver(c, &a.value(0))?;
        output(
            c,
            &a.value(0),
            &f,
            power(c, &f.p, &a.value(1), &a.value(2))?,
        )
    },
)
.borrow_objects();
pub static EQUAL: Op = Op::method(
    "PuiseuxPoly.__eq__",
    "sympy.polys.puiseux.PuiseuxPoly.__eq__",
    "PuiseuxPoly",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(equal(c, &receiver(c, &a.value(0))?.p, &a.value(1))?
            .map(Value::Bool)
            .unwrap_or(Value::NotImplemented))
    },
)
.borrow_objects();
pub static FORMAT: Op = Op::method(
    "PuiseuxPoly.__str__",
    "sympy.polys.puiseux.PuiseuxPoly.__str__",
    "PuiseuxPoly",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&format(c, &receiver(c, &a.value(0))?.p)?)),
)
.borrow_objects()
.source_documentation(Some("Return str(self)."));
crate::register_ops! { ADD, RADD, SUB, RSUB, MUL, RMUL, DIV, RDIV, POWER, EQUAL, FORMAT }
