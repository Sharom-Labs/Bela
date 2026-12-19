//! Domain elements as values ([`Value::Elem`]): reading a value as an
//! element of a domain (SymPy's `K.of_type`, `K.convert`,
//! `K.convert_from`).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

#[path = "elements/publication.rs"]
pub mod publication;

use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use bela_core::{Error, Expr, Special};
use bela_polys::domain::{Coef, Dom, PolyError};

use crate::Value;
use crate::context::Ctx;
use crate::error::{NativeError, Result};

pub fn coercion_failed(msg: String) -> NativeError {
    NativeError::Core(Error::Polynomial(format!("CoercionFailed: {msg}")))
}

/// The domain and value of an element value: a Python `int` is an element
/// of `ZZ`; a host's element object is read by the host. None for any
/// other value.
pub fn element_of(ctx: &Ctx<'_>, v: &Value) -> Result<Option<(Dom, Coef)>> {
    if matches!(v, Value::Shared(_) | Value::Foreign(_)) {
        // General source owners have no second mutable coefficient store.
        // Reify a transient mathematical input from their current fields/items.
        if let Some(element) = crate::ops::polys::sparse_element_general14::snapshot(ctx, v)? {
            return Ok(Some(element));
        }
        if let Some(element) = crate::ops::polys::fraction_element_general14::snapshot(ctx, v)? {
            return Ok(Some(element));
        }
    }
    Ok(match v {
        Value::Int(n) => Some((Dom::ZZ, Coef::Int(n.to_big()))),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some((e.dom.clone(), e.coef.clone()))
        }
        Value::Shared(_) => crate::ops::polys::element_state::read(v)?,
        Value::Foreign(_) => ctx.host.domain_element(v)?,
        _ => None,
    })
}

/// Whether elements of `k0` are of `k`'s Python type (`K.of_type`).
fn same_type(k: &Dom, k0: &Dom) -> bool {
    match (k, k0) {
        (Dom::FF(a), Dom::FF(b)) => a.p == b.p,
        (Dom::RR(_), Dom::RR(_)) | (Dom::CC(_), Dom::CC(_)) => true,
        (Dom::EX(_), Dom::EX(_)) => true,
        (Dom::Alg(a), Dom::Alg(b)) => a.modulus == b.modulus,
        _ => k == k0,
    }
}

/// The value of `c` (an element of `k0`) retagged for `k` when the two are
/// of one Python type (an `mpf` read at `k`'s precision).
fn retag(k: &Dom, c: Coef) -> Coef {
    match (k, c) {
        (Dom::RR(p), Coef::Real(x, _)) => Coef::Real(x, *p),
        (Dom::CC(p), Coef::Cplx(z, _)) => Coef::Cplx(z, *p),
        (Dom::FF(f), Coef::Mod(v)) => Coef::Mod(f.reduce(&v)),
        (_, c) => c,
    }
}

/// `K.of_type(v)`.
pub fn of_type(ctx: &Ctx<'_>, k: &Dom, v: &Value) -> Result<bool> {
    if matches!(
        k.agca(),
        Some(bela_polys::agca::AgcaRing::Local(_) | bela_polys::agca::AgcaRing::Frac(_))
    ) && crate::ops::polys::dmf_object9::is_fraction(ctx, v)?
    {
        return Ok(true);
    }
    Ok(match v {
        // `isinstance(v, int)`: a bool too.
        Value::Int(_) | Value::Bool(_) => matches!(k, Dom::ZZ),
        Value::Expr(_) => matches!(k, Dom::EXRAW(_)),
        Value::Foreign(_) if matches!(k, Dom::Agca(_)) => {
            ctx.host.domain_element_in(v, k)?.is_some()
        }
        // `isinstance(v, DMP)`, the old global ring's `dtype`.
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            matches!(k.agca(), Some(bela_polys::agca::AgcaRing::Global(_)))
        }
        v => match element_of(ctx, v)? {
            Some((k0, _)) => same_type(k, &k0),
            None => false,
        },
    })
}

/// The element of `k` that `v` is, without conversion between domains
/// (but an `int` stands for an integer of `ZZ`, `QQ`, `GF(p)`, `EXRAW` and
/// the finite extensions), as the binding's elements are read.
pub fn from_value(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Option<Coef>> {
    if let (Value::Expr(e), Dom::EXRAW(_)) = (v, k) {
        return Ok(Some(Coef::Ex(ctx.core.expr_ex_elem(e.clone()))));
    }
    let int = |n: &BigInt| -> Option<Coef> {
        match k {
            Dom::ZZ => Some(Coef::Int(n.clone())),
            Dom::QQ => Some(Coef::Rat(BigRational::from_integer(n.clone()))),
            Dom::FF(f) => Some(Coef::Mod(f.reduce(n))),
            Dom::EXRAW(_) | Dom::FinExt(_) => Some(k.from_int(n.clone())),
            _ => None,
        }
    };
    if let Some(bela_polys::agca::AgcaRing::Global(r)) = k.agca()
        && let Some(f) = ctx.host.dense_polynomial_snapshot(v)?
        && f.dom == r.dom
        && f.lev + 1 == r.ring.symbols.len()
    {
        return Ok(Some(Coef::Poly(Arc::new(
            bela_polys::rings::SPoly::from_dense(&r.ring, &f.rep),
        ))));
    }
    if let Some(coefficient) = crate::ops::polys::dmf_object9::coefficient(ctx, v, k)? {
        return Ok(Some(coefficient));
    }
    if let (Value::Foreign(_), Dom::Agca(_) | Dom::Alg(_)) = (v, k) {
        // A standalone ANP has a modulus but no unique algebraic parent.
        // A known target supplies that missing context to its storage codec.
        if let Some(c) = ctx.host.domain_element_in(v, k)? {
            return Ok(Some(c));
        }
    }
    if let Some(f) = crate::models::transport::dense_polynomial(&(v)) {
        return Ok(dense_in_global_ring(f, k));
    }
    Ok(match v {
        Value::Int(n) => int(&n.to_big()),
        Value::Bool(b) => int(&BigInt::from(u8::from(*b))),
        v => match element_of(ctx, v)? {
            Some((k0, c)) if same_type(k, &k0) => Some(retag(k, c)),
            Some((Dom::ZZ, Coef::Int(n))) => int(&n),
            _ => None,
        },
    })
}

/// A `DMP` as the element of the old global ring `k` it is: one of the
/// ring's level over the ring's ground domain.
pub fn dense_in_global_ring(
    f: &crate::dense_polynomial::DensePolynomialValue,
    k: &Dom,
) -> Option<Coef> {
    let Some(bela_polys::agca::AgcaRing::Global(ring)) = k.agca() else {
        return None;
    };
    (f.lev + 1 == ring.ngens() && f.dom == ring.dom).then(|| {
        Coef::Poly(Arc::new(bela_polys::rings::SPoly::from_dense(
            &ring.ring, &f.rep,
        )))
    })
}

/// SymPy's `_not_a_coeff(v)`: `nan`, the infinities and `zoo`, as
/// expressions or floats.
pub fn not_a_coeff(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::Float(x) => !x.is_finite(),
        Value::Expr(e) => [
            Special::NaN,
            Special::Infinity,
            Special::NegativeInfinity,
            Special::ComplexInfinity,
        ]
        .iter()
        .any(|s| *e == ctx.core.special(*s)),
        _ => false,
    }
}

fn show(ctx: &Ctx<'_>, v: &Value) -> String {
    ctx.host.to_str(v).unwrap_or_else(|_| "?".into())
}

/// The class of `k` and the `from_*` method it lacks for elements of `k0`
/// (`convert_from` then raises SymPy's `AttributeError`).
fn missing_from(k: &Dom, k0: &Dom) -> Option<(&'static str, &'static str)> {
    let method = match k0 {
        Dom::ZZ_I => "from_GaussianIntegerRing",
        Dom::QQ_I => "from_GaussianRationalField",
        _ => return None,
    };
    let cls = match k {
        Dom::ZZ if matches!(k0, Dom::QQ_I) => "IntegerRing",
        Dom::QQ if matches!(k0, Dom::ZZ_I) => "RationalField",
        Dom::FF(_) => "FiniteField",
        Dom::RR(_) => "RealField",
        _ => return None,
    };
    Some((cls, method))
}

/// Whether an algebraic field is the domain or its ground domain.
fn has_alg(d: &Dom) -> bool {
    match d {
        Dom::Alg(_) => true,
        Dom::Poly(r) | Dom::Frac(r) => has_alg(&r.dom),
        Dom::FinExt(e) => has_alg(&e.dom),
        _ => false,
    }
}

fn root_is_i(ctx: &Ctx<'_>, f: &bela_polys::anp::AlgDom) -> bool {
    ctx.core.ex_elem_expr(&f.generator) == ctx.core.special(Special::ImaginaryUnit)
}

fn poly_failure(e: PolyError) -> NativeError {
    crate::ops::polys::domains::perr(e)
}

/// `K.convert_from(a, K0)` of an element `a` of `K0`.
pub fn convert_coef(ctx: &Ctx<'_>, a: &Coef, k: &Dom, k0: &Dom) -> Result<Coef> {
    let direct = k.convert_from(a, k0);
    // `from_ExpressionDomain` and the algebraic fields' `from_*`: through
    // the expression.
    let via_sympy = k0.is_ex()
        || k0.is_exraw()
        || (matches!(k, Dom::Alg(_))
            && matches!(k0, Dom::Alg(_) | Dom::ZZ_I | Dom::QQ_I | Dom::RR(_)))
        || (matches!(k, Dom::Poly(_) | Dom::Frac(_)) && (has_alg(k0) || has_alg(k)))
        || (matches!(k, Dom::RR(_) | Dom::CC(_)) && matches!(k0, Dom::Alg(_)))
        || (matches!(k, Dom::ZZ_I | Dom::QQ_I) && matches!(k0, Dom::Alg(f) if root_is_i(ctx, f)));
    match direct {
        Err(e @ (PolyError::Memory | PolyError::ShiftOverflow | PolyError::Overflow(_))) => {
            Err(poly_failure(e))
        }
        Err(_) if via_sympy => {
            let e = ctx.core.domain_to_sympy(a, k0);
            from_sympy(ctx, &e, k)
        }
        r => r.map_err(poly_failure),
    }
}

/// `K.convert_from(v, K0)` of a value.
pub fn convert_from(ctx: &Ctx<'_>, v: &Value, k: &Dom, k0: &Dom) -> Result<Coef> {
    if let Some((cls, method)) = missing_from(k, k0) {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{cls}' object has no attribute '{method}'"
        ))));
    }
    let a = from_value(ctx, v, k0)?.ok_or_else(|| {
        coercion_failed(format!(
            "{} is not an element of {}",
            show(ctx, v),
            k0.name()
        ))
    })?;
    // Expression-domain converters call from_sympy directly. Its raised
    // exception propagates; only a declined conversion gets the generic error.
    if k0.is_ex() || k0.is_exraw() {
        return convert_coef(ctx, &a, k, k0);
    }
    convert_coef(ctx, &a, k, k0).map_err(|e| match e {
        NativeError::Core(Error::Memory | Error::Overflow(_) | Error::ShiftOverflow) => e,
        _ => coercion_failed(format!(
            "Cannot convert {} of type {} from {} to {}",
            show(ctx, v),
            ctx.host.type_repr(v),
            k0.name(),
            k.name()
        )),
    })
}

fn cannot_convert(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> NativeError {
    coercion_failed(format!(
        "Cannot convert {} of type {} to {}",
        show(ctx, v),
        ctx.host.type_repr(v),
        k.name()
    ))
}

/// SymPy's `K.convert(v)`: an element of `k` from any convertible value.
pub fn convert(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Coef> {
    // The common cases first: an element of `k`'s type, an `int` into
    // `ZZ` or `QQ`.
    match (v, k) {
        (Value::Payload(__n16_payload_0), k)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    same_type(k, &e.dom)
                } =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            return Ok(retag(k, e.coef.clone()));
        }
        (Value::Int(n), Dom::ZZ) => return Ok(Coef::Int(n.to_big())),
        (Value::Int(n), Dom::QQ) => return Ok(Coef::Rat(BigRational::from_integer(n.to_big()))),
        _ => {}
    }
    // A host element object, read once.
    let resolved;
    let v = match v {
        Value::Foreign(_) if !matches!(k, Dom::Agca(_)) => match ctx.host.domain_element(v)? {
            Some((dom, coef)) => {
                resolved = Value::element(&dom, coef);
                &resolved
            }
            None => v,
        },
        v => v,
    };
    // Standalone ANPs are accepted by their matching target modulus even
    // though they are not instances of the field-specific dtype (of_type).
    if matches!(k, Dom::Alg(_))
        && let Some(coefficient) = from_value(ctx, v, k)?
    {
        return Ok(coefficient);
    }
    if of_type(ctx, k, v)? {
        if let Some(c) = from_value(ctx, v, k)? {
            return Ok(c);
        }
    }
    if not_a_coeff(ctx, v) {
        return Err(coercion_failed(format!(
            "{} is not in any domain",
            show(ctx, v)
        )));
    }
    match v {
        Value::Int(_) | Value::Bool(_) => return convert_from(ctx, v, k, &Dom::ZZ),
        Value::Float(x) => {
            use bela_core::bela_mp::{Rnd, mpf};
            let c = Coef::Real(Box::new(mpf::from_float(*x, 53, Rnd::Nearest)), 53);
            return convert_from(ctx, &Value::element(&Dom::RR(53), c), k, &Dom::RR(53));
        }
        Value::Expr(e) => return convert_expr(ctx, e, k),
        _ => {}
    }
    if let Some((k0, c)) = element_of(ctx, v)? {
        match (&k0, &c) {
            // An `ANP` of another field (SymPy's `ANP` is no
            // `DomainElement`): a numerical domain takes a ground
            // element's coefficient.
            (Dom::Alg(_), Coef::Alg(a))
                if !matches!(k, Dom::Alg(_) | Dom::Poly(_) | Dom::Frac(_)) =>
            {
                let numerical = !matches!(k, Dom::EX(_) | Dom::EXRAW(_));
                if numerical && a.len() <= 1 {
                    let lc = a.first().cloned().unwrap_or_default();
                    return convert(ctx, &Value::element(&Dom::QQ, Coef::Rat(lc)), k);
                }
                return Err(cannot_convert(ctx, v, k));
            }
            // With SymPy's python ground types a `PythonMPQ` is no
            // `DomainElement`: it is sympified (a `Rational`) and taken by
            // `K.from_sympy`.
            (Dom::QQ, _) => {
                let e = ctx.core.domain_to_sympy(&c, &Dom::QQ);
                return convert_expr(ctx, &e, k);
            }
            _ => return convert_from(ctx, v, k, &k0),
        }
    }
    // Anything `sympify(strict=True)` accepts.
    if !matches!(v, Value::List(_) | Value::Tuple(_)) {
        if let Some(Value::Expr(e)) = ctx.host.try_sympify(ctx.core, v, true)? {
            return convert_expr(ctx, &e, k);
        }
    }
    Err(cannot_convert(ctx, v, k))
}

/// `K.convert(e)` of an expression: `K.from_sympy(e)`, a `TypeError` or
/// `ValueError` of it reported as `CoercionFailed` naming the element.
fn convert_expr(ctx: &Ctx<'_>, e: &Expr, k: &Dom) -> Result<Coef> {
    ctx.core
        .domain_convert_expr(e, k)
        .map_err(NativeError::Core)
}

/// `K.from_sympy(e)`.
/// A from_sympy entry point receives symbolic coefficients, not arbitrary
/// inputs for Domain.convert. Keep the reference's first attribute failure.
pub fn from_sympy_value(ctx: &Ctx<'_>, value: &Value, k: &Dom) -> Result<Coef> {
    if !matches!(value, Value::Expr(_)) && k.is_exraw() {
        return Err(coercion_failed(format!(
            "Expecting an Expr instance but found: {}",
            ctx.host.type_name(value)
        )));
    }
    if !matches!(value, Value::Expr(_)) {
        let attribute = match k {
            Dom::ZZ => Some("is_Integer"),
            Dom::QQ => Some("is_Rational"),
            _ => None,
        };
        if let Some(attribute) = attribute {
            if matches!(value, Value::Foreign(_)) {
                // Actual duck-typed attributes are runtime services; never
                // silently convert a missing attribute into sympification.
                ctx.host.get_method(value, attribute)?;
            } else {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute '{attribute}'",
                    ctx.host.type_name(value)
                ))
                .into());
            }
        }
    }
    let expression = if k.is_ex() {
        ctx.sympify_expr(value)?
    } else {
        ctx.basic(value)?
    };
    from_sympy(ctx, &expression, k)
}

pub fn from_sympy(ctx: &Ctx<'_>, e: &Expr, k: &Dom) -> Result<Coef> {
    ctx.core
        .domain_from_sympy(e, k)
        .map_err(|error| composite_expression_error(ctx, k, &Value::Expr(e.clone()), error.into()))
}

/// Direct expression construction in a composite domain reports the whole
/// expression and the source parent, instead of leaking a coefficient error.
/// This is intentionally not Domain.convert, which reports CoercionFailed.
pub fn composite_expression_error(
    ctx: &Ctx<'_>,
    k: &Dom,
    expression: &Value,
    error: NativeError,
) -> NativeError {
    let (ring, field, kind) = match k {
        Dom::Poly(ring) => (ring, false, "a polynomial"),
        Dom::Frac(ring) => (ring, true, "a rational function"),
        _ => return error,
    };
    if !matches!(expression, Value::Expr(_)) {
        return error;
    }
    let declined = ctx.host.is_coercion_error(&error)
        || matches!(&error, NativeError::Core(Error::Polynomial(message))
            if message.starts_with("expected an expression convertible to a polynomial in "));
    if !declined {
        return error;
    }
    let made = (|| -> Result<NativeError> {
        let parent = crate::ops::slim_po3_publish::definition_parent(ctx, ring, field)?;
        Ok(Error::InvalidArgument(format!(
            "expected an expression convertible to {kind} in {}, got {}",
            ctx.host.to_str(&parent)?,
            ctx.host.to_str(expression)?,
        ))
        .into())
    })();
    made.unwrap_or_else(|error| error)
}

/// An element of `k` from `v` (an element as it is, else converted).
pub fn elem(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Coef> {
    convert(ctx, v, k)
}

/// `K(*args)` (`Domain.__call__`, SymPy's `K.new`): the element the
/// domain's element type makes of the arguments (`int(x)` for `ZZ`,
/// `PythonMPQ(p[, q])` for `QQ`, ...; the other domains convert).
pub fn new_element(ctx: &Ctx<'_>, k: &Dom, args: &[Value]) -> Result<Coef> {
    let int = |v: &Value| -> Result<BigInt> {
        match v {
            Value::Int(n) => Ok(n.to_big()),
            Value::Bool(b) => Ok(BigInt::from(u8::from(*b))),
            v => Ok(ctx.host.int(v)?.to_big()),
        }
    };
    let mpq_type = || {
        NativeError::Core(Error::Type(
            "PythonMPQ() requires numeric or string argument".into(),
        ))
    };
    match (k, args) {
        (Dom::ZZ, [v]) => Ok(Coef::Int(int(v)?)),
        (Dom::QQ, [p, q]) => match (p, q) {
            (Value::Int(p), Value::Int(q)) => {
                if q.to_big() == BigInt::from(0) {
                    return Err(NativeError::Core(Error::ZeroDivision(format!(
                        "Zero divisor {p}/{q}"
                    ))));
                }
                Ok(Coef::Rat(BigRational::new(p.to_big(), q.to_big())))
            }
            _ => Err(mpq_type()),
        },
        (Dom::QQ, [v]) => match v {
            Value::Int(n) => Ok(Coef::Rat(BigRational::from_integer(n.to_big()))),
            Value::Float(x) if x.is_finite() => BigRational::from_float(*x)
                .map(Coef::Rat)
                .ok_or_else(mpq_type),
            Value::Float(x) => Err(NativeError::Core(Error::InvalidArgument(format!(
                "cannot convert {x} to a fraction"
            )))),
            v => match element_of(ctx, v)? {
                Some((Dom::QQ, c)) => Ok(retag(k, c)),
                _ => Err(mpq_type()),
            },
        },
        (Dom::FF(f), [v]) => match element_of(ctx, v)? {
            Some((Dom::FF(_), Coef::Mod(m))) => Ok(Coef::Mod(f.reduce(&m))),
            _ => Ok(Coef::Mod(f.reduce(&int(v)?))),
        },
        // `GaussianElement.new(x, y)`: each part converted by the base.
        (Dom::ZZ_I, [x, y]) => match (convert(ctx, x, &Dom::ZZ)?, convert(ctx, y, &Dom::ZZ)?) {
            (Coef::Int(a), Coef::Int(b)) => Ok(Coef::GInt(Box::new((a, b)))),
            _ => unreachable!("integers"),
        },
        (Dom::QQ_I, [x, y]) => {
            let part = |v: &Value| -> Result<BigRational> {
                Ok(match convert(ctx, v, &Dom::QQ)? {
                    Coef::Rat(q) => q,
                    Coef::Int(n) => BigRational::from_integer(n),
                    _ => unreachable!("rationals"),
                })
            };
            Ok(Coef::GRat(Box::new((part(x)?, part(y)?))))
        }
        (_, [v]) => convert(ctx, v, k),
        _ => Err(NativeError::Core(Error::Type(
            "expected one argument".into(),
        ))),
    }
}

// ---------- printing ----------

pub use bela_native_poly_values::models::element_format::{
    dm_repr, repr, ring_repr, sstr, str, to_expr, type_name, type_repr,
};
