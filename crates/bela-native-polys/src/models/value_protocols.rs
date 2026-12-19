//! Original Value protocol bodies, owned by the polynomial area.
use crate::Value;
use crate::payload::{Payload, Render};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::fmt;
use std::fmt::Debug;
use bela_core::Expr;
pub use bela_native_poly_values::models::domain::domain_class_name;
use bela_polytools::prelude::PolyBasicContext;
pub fn render(payload: &Payload, mode: Render) -> crate::Result<String> {
    let value = super::transport::value(payload);
    let value = &value;
    if mode == Render::Str {
        match value {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                return crate::elements::str(&e);
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::MATRIX_REP
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let m = crate::models::transport::MATRIX_REP
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                return crate::ops::polys::matrixrep::text(&m, false);
            }
            _ => {}
        }
    }
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            bela_core::display::to_str_checked(&value.to_expr().expect("a poly"))?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let d = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            d.name()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::elements::repr(&e)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let (r, field) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::elements::ring_repr(r, *field)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::elements::dm_repr(&m)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::matrixrep::text(&m, true)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let g = crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::groebner::groebner_str(g)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::agca::module_repr(m)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let i = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::agca::ideal_value_repr(i)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::agca::element_repr(&e.module, &e.data)?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            p.py_repr()?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let a = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            a.py_repr()?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            p.py_repr()?
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let r = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::puiseux::ring_repr(r)?
        }
        _ => unreachable!("polys descriptor selected outside its owner"),
    })
}
pub fn debug(payload: &Payload, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let value = super::transport::value(payload);
    match &value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            p.fmt(f)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let a = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "{a:?}")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "{p:?}")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let r = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "{r:?}")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "{:?}", p.poly)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let d = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            f.write_str(&d.name())
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "{:?}", e.coef)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let (r, _) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "{:?}", r.symbols)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            f.write_str("<DomainMatrix>")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            m.fmt(f)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let g = crate::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            write!(f, "GroebnerBasis({:?})", g.g.basis)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            f.debug_struct("Module").field("rank", &m.rank).finish()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            f.write_str("<Ideal>")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            f.debug_struct(e.class_name())
                .field("rank", &e.module.rank)
                .finish()
        }
        _ => unreachable!("polys descriptor selected outside its owner"),
    }
}
pub fn to_expr(payload: &Payload) -> Option<bela_core::Expr> {
    let value = super::transport::value(payload);
    match &value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let context = p
                    .poly
                    .gens
                    .first()
                    .map(Expr::context)
                    .unwrap_or_else(|| bela_core::Context::global().clone());
                Some(context.poly_node(&p.poly, p.pure))
            }
        }
        _ => None,
    }
}
pub fn builtin_type_name(payload: &Payload) -> Option<&'static str> {
    let value = super::transport::value(payload);
    Some(match &value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let d = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            domain_class_name(d)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::agca::module_type(m).0
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            "ModuleImplementedIdeal"
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            e.class_name()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            p.class_name()
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            if m.is_dense() { "DDM" } else { "SDM" }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            "ANP"
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            "PuiseuxPoly"
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            "PuiseuxRing"
        }
        _ => return None,
    })
}
pub fn type_name(payload: &Payload) -> &'static str {
    builtin_type_name(payload).unwrap_or_else(|| {
        let value = super::transport::value(payload);
        match &value {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                "Poly"
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let _ = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                "polynomial domain element"
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, (_, true))) =>
            {
                let (_, true) = crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                "FracField"
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, (_, false))) =>
            {
                let (_, false) = crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                "PolyRing"
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                "DomainMatrix"
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::GROEBNER
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::GROEBNER
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                "GroebnerBasis"
            }
            _ => unreachable!("owner descriptor type"),
        }
    })
}
