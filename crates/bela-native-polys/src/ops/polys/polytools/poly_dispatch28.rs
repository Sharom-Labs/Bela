//! Shared-table operations of `sympy.polys.rings` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `half_gcdex(f, g)`
pub static POLYELEMENT_HALF_GCDEX: Op = Op::method(
    "PolyElement.half_gcdex",
    "sympy.polys.rings.PolyElement.half_gcdex",
    "PolyElement",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    polyelement_half_gcdex,
)
.borrow_objects();

pub fn polyelement_half_gcdex(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_half_gcdex", vec![this, a.value(1)])
}

/// `gcdex(f, g)`
pub static POLYELEMENT_GCDEX: Op = Op::method(
    "PolyElement.gcdex",
    "sympy.polys.rings.PolyElement.gcdex",
    "PolyElement",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    polyelement_gcdex,
)
.borrow_objects();

pub fn polyelement_gcdex(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_gcdex", vec![this, a.value(1)])
}

/// `resultant(f, g)`
pub static POLYELEMENT_RESULTANT: Op = Op::method(
    "PolyElement.resultant",
    "sympy.polys.rings.PolyElement.resultant",
    "PolyElement",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    polyelement_resultant,
)
.borrow_objects();

pub fn polyelement_resultant(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_resultant", vec![this, a.value(1)])
}

/// `discriminant(f)`
pub static POLYELEMENT_DISCRIMINANT: Op = Op::method(
    "PolyElement.discriminant",
    "sympy.polys.rings.PolyElement.discriminant",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_discriminant,
)
.borrow_objects();

pub fn polyelement_discriminant(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_discriminant", vec![this])
}

/// `decompose(f)`
pub static POLYELEMENT_DECOMPOSE: Op = Op::method(
    "PolyElement.decompose",
    "sympy.polys.rings.PolyElement.decompose",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_decompose,
)
.borrow_objects();

pub fn polyelement_decompose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.truthy(&attr::get(
        c,
        &attr::get(c, &this, "ring")?,
        "is_univariate",
    )?)? {
        let ring = attr::get(c, &this, "ring")?;
        attr::call(c, &ring, "dup_decompose", vec![this])
    } else {
        Err(crate::NativeError::raised(
            c,
            "sympy.polys.rings",
            "MultivariatePolynomialError",
            vec![Value::str("polynomial decomposition")],
        ))
    }
}

/// `shift(f, a)`
pub static POLYELEMENT_SHIFT: Op = Op::method(
    "PolyElement.shift",
    "sympy.polys.rings.PolyElement.shift",
    "PolyElement",
    &[pos("f", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    polyelement_shift,
)
.borrow_objects();

pub fn polyelement_shift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.truthy(&attr::get(
        c,
        &attr::get(c, &this, "ring")?,
        "is_univariate",
    )?)? {
        let ring = attr::get(c, &this, "ring")?;
        attr::call(c, &ring, "dup_shift", vec![this, a.value(1)])
    } else {
        Err(crate::NativeError::raised(
            c,
            "sympy.polys.rings",
            "MultivariatePolynomialError",
            vec![Value::str("shift: use shift_list instead")],
        ))
    }
}

/// `shift_list(f, a)`
pub static POLYELEMENT_SHIFT_LIST: Op = Op::method(
    "PolyElement.shift_list",
    "sympy.polys.rings.PolyElement.shift_list",
    "PolyElement",
    &[pos("f", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    polyelement_shift_list,
)
.borrow_objects();

pub fn polyelement_shift_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_shift", vec![this, a.value(1)])
}

/// `sturm(f)`
pub static POLYELEMENT_STURM: Op = Op::method(
    "PolyElement.sturm",
    "sympy.polys.rings.PolyElement.sturm",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_sturm,
)
.borrow_objects();

pub fn polyelement_sturm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.truthy(&attr::get(
        c,
        &attr::get(c, &this, "ring")?,
        "is_univariate",
    )?)? {
        let ring = attr::get(c, &this, "ring")?;
        attr::call(c, &ring, "dup_sturm", vec![this])
    } else {
        Err(crate::NativeError::raised(
            c,
            "sympy.polys.rings",
            "MultivariatePolynomialError",
            vec![Value::str("sturm sequence")],
        ))
    }
}

/// `gff_list(f)`
pub static POLYELEMENT_GFF_LIST: Op = Op::method(
    "PolyElement.gff_list",
    "sympy.polys.rings.PolyElement.gff_list",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_gff_list,
)
.borrow_objects();

pub fn polyelement_gff_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_gff_list", vec![this])
}

/// `norm(f)`
pub static POLYELEMENT_NORM: Op = Op::method(
    "PolyElement.norm",
    "sympy.polys.rings.PolyElement.norm",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_norm,
)
.borrow_objects();

pub fn polyelement_norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_norm", vec![this])
}

/// `sqf_norm(f)`
pub static POLYELEMENT_SQF_NORM: Op = Op::method(
    "PolyElement.sqf_norm",
    "sympy.polys.rings.PolyElement.sqf_norm",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_sqf_norm,
)
.borrow_objects();

pub fn polyelement_sqf_norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_sqf_norm", vec![this])
}

/// `sqf_part(f)`
pub static POLYELEMENT_SQF_PART: Op = Op::method(
    "PolyElement.sqf_part",
    "sympy.polys.rings.PolyElement.sqf_part",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_sqf_part,
)
.borrow_objects();

pub fn polyelement_sqf_part(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_sqf_part", vec![this])
}

/// `sqf_list(f, all=False)`
pub static POLYELEMENT_SQF_LIST: Op = Op::method(
    "PolyElement.sqf_list",
    "sympy.polys.rings.PolyElement.sqf_list",
    "PolyElement",
    &[pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    polyelement_sqf_list,
)
.borrow_objects();

pub fn polyelement_sqf_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call_kw(
        c,
        &ring,
        "dmp_sqf_list",
        vec![this],
        vec![("all".into(), a.value(1))],
    )
}

/// `factor_list(f)`
pub static POLYELEMENT_FACTOR_LIST: Op = Op::method(
    "PolyElement.factor_list",
    "sympy.polys.rings.PolyElement.factor_list",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    polyelement_factor_list,
)
.borrow_objects();

pub fn polyelement_factor_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    attr::call(c, &ring, "dmp_factor_list", vec![this])
}

crate::register_ops! {
    POLYELEMENT_HALF_GCDEX,
    POLYELEMENT_GCDEX,
    POLYELEMENT_RESULTANT,
    POLYELEMENT_DISCRIMINANT,
    POLYELEMENT_DECOMPOSE,
    POLYELEMENT_SHIFT,
    POLYELEMENT_SHIFT_LIST,
    POLYELEMENT_STURM,
    POLYELEMENT_GFF_LIST,
    POLYELEMENT_NORM,
    POLYELEMENT_SQF_NORM,
    POLYELEMENT_SQF_PART,
    POLYELEMENT_SQF_LIST,
    POLYELEMENT_FACTOR_LIST,
}

// A6.4 metadata of existing immutable mathematical values. Source-owned
// instances still use their ordinary ring field and current field getters.
pub static SPARSE_ELEMENT_DATA: crate::object::value::ValueAttrs =
    crate::object::value::ValueAttrs {
        class: "DomainElement",
        attrs: &[("ring", |c, value| {
            if let Some(element) = crate::models::transport::elem(&(value))
                && let bela_polys::domain::Dom::Poly(ring) = &element.dom
            {
                return Ok(Value::Ring(ring.clone(), false));
            }
            Err(bela_core::Error::Attribute(format!(
                "'{}' object has no attribute 'ring'",
                c.host.type_name(value)
            ))
            .into())
        })],
    };
pub fn ring_definition(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<std::sync::Arc<bela_polys::rings::PolyRing>> {
    c.poly_ring(value)?
        .filter(|(_, field)| !field)
        .map(|(ring, _)| ring)
        .ok_or_else(|| bela_core::Error::Type("expected a polynomial ring".into()).into())
}
pub static SPARSE_RING_DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "PolyRing",
    attrs: &[
        ("symbols", |c, value| {
            let ring = ring_definition(c, value)?;
            Ok(Value::Tuple(
                ring.symbols
                    .iter()
                    .map(|g| Value::Expr(c.core.gen_expr(g)))
                    .collect(),
            ))
        }),
        ("order", |c, value| {
            let ring = ring_definition(c, value)?;
            let index = ["lex", "grlex", "grevlex", "ilex", "igrlex", "igrevlex"]
                .iter()
                .position(|name| *name == ring.order.name())
                .expect("six mathematical monomial orders");
            Ok(super::order_object15::default_order(index))
        }),
        ("zero", |c, value| {
            let ring = ring_definition(c, value)?;
            let domain = bela_polys::domain::Dom::Poly(ring);
            let output = super::sparse_element_general14::source_owner(
                c,
                Value::element(&domain, domain.zero()),
            )?;
            if crate::object::instance::of(&output).is_some() {
                crate::object::attr::set(c, &output, "ring", value.clone())?;
            }
            Ok(output)
        }),
        ("zero_monom", |c, value| {
            let ring = ring_definition(c, value)?;
            Ok(Value::Tuple(vec![Value::int(0); ring.ngens()]))
        }),
        ("domain", |c, value| {
            let ring = ring_definition(c, value)?;
            Ok(Value::Domain(ring.dom.clone()))
        }),
        ("ngens", |c, value| {
            let ring = ring_definition(c, value)?;
            Ok(Value::int_u64(ring.ngens() as u64))
        }),
        ("is_univariate", |c, value| {
            let ring = ring_definition(c, value)?;
            Ok(Value::Bool(ring.ngens() == 1))
        }),
    ],
};
crate::register_value_attrs! { SPARSE_ELEMENT_DATA, SPARSE_RING_DATA, }
