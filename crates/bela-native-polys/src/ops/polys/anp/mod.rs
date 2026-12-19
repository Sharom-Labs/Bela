//! `ANP`: a standalone element of `K[x]/(mod)`, a dense univariate
//! representative with its modulus and ground domain, as SymPy's `ANP`.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[path = "methods.rs"]
pub mod methods;

use super::dense::{coef_in, poly_error};
use crate::{Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::densebasic::{self as db};
use bela_polys::domain::{Coef, Dom};

pub use bela_native_poly_values::AnpValue;

fn zero(ctx: &Ctx<'_>, input: &Value, dom: Dom) -> Result<AnpValue> {
    let modulus = dup_arg(ctx, input, &dom, false)?;
    let mut result = AnpValue::with_parts(vec![], modulus, dom);
    // `dup_arg` strips leading zeros; retain carriers from its actual suffix.
    if result.dom == Dom::QQ && let Value::List(items) = input {
        result.retain_integer_modulus(items);
    }
    Ok(result)
}

pub fn value(f: AnpValue) -> Value {
    Value::Anp(Arc::new(f))
}

/// The existing algebraic-domain element carrier is the same immutable
/// mathematical ANP as the standalone polynomial-class carrier.
pub fn element_snapshot(dom: &Dom, coefficient: &Coef) -> Option<Arc<AnpValue>> {
    let (Dom::Alg(field), Coef::Alg(rep)) = (dom, coefficient) else {
        return None;
    };
    let rationals =
        |values: &[num_rational::BigRational]| values.iter().cloned().map(Coef::Rat).collect();
    Some(Arc::new(AnpValue::with_parts(rationals(rep), rationals(&field.modulus), Dom::QQ)))
}

/// The receiver of an `ANP` method.
pub fn receiver(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<AnpValue>> {
    ctx.host
        .anp_value(v)?
        .ok_or_else(|| Error::Type("ANP expected".into()).into())
}

/// The other operand of `f`: an `ANP`, or an element of an algebraic field
/// as the standalone `ANP` over `QQ` it stands for.
pub fn operand(ctx: &Ctx<'_>, f: &AnpValue, v: &Value) -> Result<Arc<AnpValue>> {
    if let Some(g) = ctx.host.anp_value(v)? {
        return Ok(g);
    }
    let element = match v {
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
        Value::Foreign(_) => ctx.host.domain_element(v)?,
        _ => None,
    };
    if let Some((Dom::Alg(field), Coef::Alg(rep))) = element {
        let rationals =
            |f: &[num_rational::BigRational]| f.iter().cloned().map(Coef::Rat).collect();
        return Ok(Arc::new(AnpValue::with_parts(rationals(&rep), rationals(&field.modulus), Dom::QQ)));
    }
    Err(poly_error(
        "UnificationFailed",
        format!("Cannot unify {} with {}", f.py_repr()?, ctx.host.to_str(v)?),
    ))
}

/// A `DMP`, a dict of univariate monomials, a list of coefficients or
/// (`ground`) one coefficient, as the constructor reads its parts.
pub fn dup_arg(ctx: &Ctx<'_>, x: &Value, k: &Dom, ground: bool) -> Result<Vec<Coef>> {
    match x {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let f = crate::models::transport::DENSE_POLYNOMIAL
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    f.lev == 0
                } =>
        {
            let f = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            return Ok(f.rep.leaf().clone());
        }
        Value::List(items) => {
            let coefficients = items
                .iter()
                .map(|c| coef_in(ctx, c, k))
                .collect::<Result<Vec<_>>>()?;
            return Ok(db::dup_strip(coefficients));
        }
        _ => {}
    }
    let mapping = match x {
        Value::Dict(items) => Some(items.clone()),
        Value::Foreign(_) if ctx.host.type_name(x) == "dict" => match ctx.host.items(x)? {
            Some(crate::Items::Mapping(items)) => Some(items),
            _ => None,
        },
        _ => None,
    };
    if let Some(items) = mapping {
        let mut terms = Vec::with_capacity(items.len());
        for (monomial, coefficient) in &items {
            let degree = match monomial {
                Value::Tuple(exponents) if ground => {
                    let [exponent] = exponents.as_slice() else {
                        return Err(Error::InvalidArgument(
                            "expected a univariate monomial".into(),
                        )
                        .into());
                    };
                    super::dense::usize_arg(ctx, exponent, "exponent")?
                }
                exponent => super::dense::usize_arg(ctx, exponent, "exponent")?,
            };
            terms.push((vec![degree], coef_in(ctx, coefficient, k)?));
        }
        return Ok(db::dmp_from_dict(&terms, 0, k).leaf().clone());
    }
    if ground {
        return Ok(db::dup_strip(vec![coef_in(ctx, x, k)?]));
    }
    Err(Error::Type("expected a list of coefficients".into()).into())
}
