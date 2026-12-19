//! Source-record publication of transient mathematical snapshots.
//! Callers supply the logical source parent: mathematical equality or a fresh
//! PolyRing projection is never a substitute for that object's identity.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{domain::Coef, fields::SFrac, rings::SPoly};

/// Reconstruct a fresh mathematical parent only at a producer boundary. A
/// previously projected definition must reuse its exact source owner instead.
/// No mutable mathematical carrier is retained beside the source record.
pub fn definition_parent(
    c: &Ctx<'_>,
    ring: &std::sync::Arc<bela_polys::rings::PolyRing>,
    field: bool,
) -> Result<Value> {
    if let Some(source) = crate::ops::polys::parents::source_of(ring, field) {
        return Ok(Value::Shared(source));
    }
    let spec = if field {
        &crate::ops::polys::field_general14::CLASS
    } else {
        &crate::ops::polys::ring_general14::CLASS
    };
    let cls = base::global_value(
        c,
        spec.module,
        spec.name,
        Value::ClassIdentity(spec.identity()),
    )?;
    let symbols = Value::Tuple(
        ring.symbols
            .iter()
            .map(|generator| Value::Expr(bela_polytools::bridge::gen_expr(generator)))
            .collect(),
    );
    let arguments = vec![
        symbols,
        Value::Domain(ring.dom.clone()),
        Value::str(ring.order.name()),
    ];
    let constructor = if field {
        &super::slim_po3_family::FIELD_NEW
    } else {
        &super::slim_po3_family::RING_NEW
    };
    let source =
        match c
            .host
            .construct_native_program(c, &cls, constructor, constructor, &arguments, &[])?
        {
            Some(source) => source,
            None => base::construct(c, &cls, arguments, vec![])?,
        };
    // Reentrant/runtime constructors may have completed publication of this
    // same definition while its first candidate was being built. Keep that
    // canonical source instead of overwriting its weak association.
    if let Some(existing) = crate::ops::polys::parents::source_of(ring, field) {
        return Ok(Value::Shared(existing));
    }
    let shared = match &source {
        Value::Shared(shared) => Some(shared.clone()),
        _ => c.host.shared_object(&source)?,
    };
    if let Some(shared) = shared {
        crate::ops::polys::parents::remember_source(ring, field, &shared);
        return Ok(Value::Shared(shared));
    }
    Ok(source)
}

/// Whether this is a general source instance, rather than an intrinsic
/// coefficient carrier. This is representation metadata, not operand policy.
pub fn source_instance(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    c.host.has_general_instance(value)
}

/// Decode either exponent representation into source dictionary entries.
/// Coefficients remain values in the polynomial's original ground domain.
pub fn coefficient_entries(coef: &Coef) -> Result<Value> {
    crate::elements::publication::polynomial_entries(coef)
}

pub use crate::elements::publication::source_polynomial as sparse_coefficient;

pub fn fraction_coefficient_like(c: &Ctx<'_>, receiver: &Value, coef: &Coef) -> Result<Value> {
    use std::sync::Arc;
    let (numer, denom) = match coef {
        Coef::Frac(f) => (
            Coef::Poly(Arc::new(f.numer.clone())),
            Coef::Poly(Arc::new(f.denom.clone())),
        ),
        Coef::BigFrac(f) => (
            Coef::BigPoly(Arc::new(f.numer.clone())),
            Coef::BigPoly(Arc::new(f.denom.clone())),
        ),
        _ => return Err(bela_core::Error::Type("expected a fraction coefficient".into()).into()),
    };
    let field = attr::get(c, receiver, "field")?;
    let parent = attr::get(c, &field, "ring")?;
    let numer = sparse_coefficient(c, &parent, &numer)?;
    let denom = sparse_coefficient(c, &parent, &denom)?;
    attr::call(c, receiver, "raw_new", vec![numer, denom])
}

pub fn coefficients(poly: &SPoly) -> Value {
    Value::Dict(
        poly.terms
            .in_order()
            .map(|(monom, coef)| {
                (
                    Value::Tuple(
                        monom
                            .iter()
                            .map(|&n| Value::Int(bela_core::Integer::from_big(n.into())))
                            .collect(),
                    ),
                    Value::element(&poly.ring.dom, coef.clone()),
                )
            })
            .collect(),
    )
}
/// Source `self.new(data)`: retains subclasses and an overridden builder.
pub fn sparse_like(c: &Ctx<'_>, receiver: &Value, poly: &SPoly) -> Result<Value> {
    attr::call(c, receiver, "new", vec![coefficients(poly)])
}
/// A new ordinary PolyElement associated with this exact parent record.
pub fn sparse(c: &Ctx<'_>, parent: &Value, poly: &SPoly) -> Result<Value> {
    let spec = &crate::ops::polys::sparse_element_general14::CLASS;
    let class = base::global_value(
        c,
        "sympy.polys.rings",
        "PolyElement",
        Value::ClassIdentity(spec.identity()),
    )?;
    base::construct(c, &class, vec![parent.clone(), coefficients(poly)], vec![])
}
/// The fraction arithmetic has already normalized the snapshot. Re-publication
/// is a raw source reconstruction, not a second cancellation algorithm.
pub fn fraction_like(c: &Ctx<'_>, receiver: &Value, value: &SFrac) -> Result<Value> {
    let field = attr::get(c, receiver, "field")?;
    let parent = attr::get(c, &field, "ring")?;
    let numerator = sparse(c, &parent, &value.numer)?;
    let denominator = sparse(c, &parent, &value.denom)?;
    attr::call(c, receiver, "raw_new", vec![numerator, denominator])
}
pub use crate::ops::polys::puiseux_general14::like as puiseux_like;
// These are internal data-publication seams; public callers enter through the
// operation table's mathematical methods, not additional ABI exports.
crate::register_ops! {}
