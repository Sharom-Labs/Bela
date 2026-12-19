//! Exact pre-existing conversion, sympification and truth policy.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::payload::Payload;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{NativeError, Result, Value};
use bela_core::{Context, Error, Expr};
pub fn native_convert(payload: &Payload, ctx: &Context) -> Option<Expr> {
    let value = crate::models::transport::value(payload);
    let v = &value;
    match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(
                        e.coef,
                        bela_polys::domain::Coef::Real(_, _)
                            | bela_polys::domain::Coef::Cplx(_, _)
                    )
                } =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            ctx.import(&crate::elements::to_expr(&e)).ok()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            v.to_expr()
        }
        Value::Shared(_) => v.to_expr(),
        _ => None,
    }
}
pub fn runtime_object_convert(v: &Value, ctx: &Context) -> Option<Expr> {
    match v {
        Value::RuntimeObject(o) if crate::ops::tier1_poly_finish::is_mp(&o.class) => {
            crate::ops::tier1_poly_finish::mp_expr(ctx, o).ok()
        }
        _ => None,
    }
}
pub fn native_sympify(payload: &Payload, ctx: &Context) -> Result<Expr> {
    let value = crate::models::transport::value(payload);
    let v = &value;
    if match &(v) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom, bela_polys::domain::Dom::EX(_))
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    } {
        return Err(Error::Sympify(
            "SympifyError: \"cannot sympify object of type <class 'sympy.polys.domains.expressiondomain.ExpressionDomain.Expression'>\"".into(),
        ).into());
    }
    if let Some(e) = native_convert(payload, ctx) {
        return ctx.import(&e).map_err(NativeError::from);
    }
    match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType("Domain")))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(crate::elements::to_expr(&e))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (..))) =>
        {
            let (..) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType("PolyRing")))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType("DDM/SDM")))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType("DomainMatrix")))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(Error::SympifyType("sympy.polys.polyclasses.DMP_Python").into())
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(Error::SympifyType("sympy.polys.polyclasses.ANP").into())
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(Error::SympifyType("PuiseuxPoly").into())
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(Error::SympifyType("PuiseuxRing").into())
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType("GroebnerBasis")))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType(
                crate::ops::polys::agca::module_type(m).1,
            )))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType(match e.kind {
                crate::ModuleElementKind::Free => "sympy.polys.agca.modules.FreeModuleElement",
                crate::ModuleElementKind::Quotient => {
                    "sympy.polys.agca.modules.QuotientModuleElement"
                }
            })))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Err(NativeError::Core(Error::SympifyType(
                "sympy.polys.agca.ideals.ModuleImplementedIdeal",
            )))
        }
        Value::Expr(_) => {
            unreachable!("converted above")
        }
        Value::Int(_) => {
            unreachable!("converted above")
        }
        Value::Float(_) => {
            unreachable!("converted above")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            unreachable!("converted above")
        }
        _ => unreachable!("owner sympification descriptor"),
    }
}
pub fn legacy_truth(payload: &Payload) -> Result<bool> {
    let value = crate::models::transport::value(payload);
    let v = &value;
    Ok(match v {
        Value::Class(_) => true,
        Value::ClassIdentity(_) => true,
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (..))) =>
        {
            let (..) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            !e.coef.is_zero()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                !bela_polys::densebasic::dmp_zero_p(
                    &p.poly.rep,
                    p.poly.gens.len().saturating_sub(1),
                )
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match &**m {
                bela_polys::matrices::Rep::Dense(d) => d.rows != 0,
                bela_polys::matrices::Rep::Sparse(s) => !s.a.is_empty(),
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let a = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            !a.is_zero()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            !p.p.is_zero()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let core = bela_core::Context::global();
                let ctx = crate::Ctx::new(core, &crate::NativeHost);
                crate::ops::polys::dmp::truth::default_value(&ctx, p)?
            }
        }
        _ => unreachable!("owner truth descriptor"),
    })
}

use crate::context::protocols::exact_number;
use num_bigint::BigInt;
pub fn exact_fraction(payload: &Payload) -> Option<(BigInt, BigInt)> {
    let value = crate::models::transport::value(payload);
    let v = &value;
    match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match &element.coef {
                bela_polys::domain::Coef::Int(i) => Some((i.clone(), BigInt::from(1))),
                bela_polys::domain::Coef::Rat(r) => Some((r.numer().clone(), r.denom().clone())),
                _ => None,
            }
        }
        _ => None,
    }
}

fn gaussian(value: &Value) -> Option<(num_rational::BigRational, num_rational::BigRational)> {
    let __n16_source_83 = value;
    let Some(element) = crate::models::transport::elem(&__n16_source_83) else {
        return None;
    };
    match &element.coef {
        bela_polys::domain::Coef::GInt(value) => Some((
            num_rational::BigRational::from_integer(value.0.clone()),
            num_rational::BigRational::from_integer(value.1.clone()),
        )),
        bela_polys::domain::Coef::GRat(value) => Some((value.0.clone(), value.1.clone())),
        _ => None,
    }
}
fn gaussian_equal(a: &Value, b: &Value) -> Option<bool> {
    let (Some(a), Some(b)) = (
        crate::models::transport::elem(&a),
        crate::models::transport::elem(&b),
    ) else {
        return None;
    };
    use bela_polys::domain::Coef;
    match (&a.coef, &b.coef) {
        (Coef::GInt(a), Coef::GInt(b)) => Some(a == b),
        (Coef::GRat(a), Coef::GRat(b)) => Some(a == b),
        (Coef::GInt(_), Coef::GRat(_)) | (Coef::GRat(_), Coef::GInt(_)) => Some(false),
        _ => None,
    }
}
pub fn early_equal(a: &Value, b: &Value) -> Option<bool> {
    if ((match &(a) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }) || (match &(b) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    })) && let (Some((p, q)), Some((r, s))) = (exact_number(a), exact_number(b))
    {
        return Some(p * s == r * q);
    }
    if let Some(equal) = super::inexact::equal(a, b) {
        return Some(equal);
    }
    if let Some(equal) = gaussian_equal(a, b) {
        return Some(equal);
    }
    match (a, b) {
        (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some()
                && crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_1)
                    .is_some() =>
        {
            let x = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            let y = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_1)
                .expect("checked descriptor");
            Some(x == y)
        }
        _ => None,
    }
}
pub fn early_compare(op: &str, a: &Value, b: &Value) -> Option<Result<bool>> {
    if let Some(result) = super::inexact::compare(op, a, b) {
        return Some(result);
    }
    let ord = |value| crate::context::protocols::compare_order(op, value);
    if matches!(op, "<" | ">")
        && let (Some((ax, ay)), Some((bx, by))) = (gaussian(a), gaussian(b))
    {
        return Some(Ok(ord(Some(ay.cmp(&by).then_with(|| ax.cmp(&bx))))));
    }
    if ((match &(a) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }) || (match &(b) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    })) && let (Some((p, q)), Some((r, s))) = (exact_number(a), exact_number(b))
    {
        return Some(Ok(ord(Some((p * s).cmp(&(r * q))))));
    }
    None
}
