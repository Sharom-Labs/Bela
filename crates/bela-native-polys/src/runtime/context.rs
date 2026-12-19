//! Polynomial context policy, preserving PO3's host order and source leases.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polytools::prelude::PolyBasicContext;

/// The existing ring/field projection body, using the ORIGINAL caller context.
pub fn ring(c: &Ctx<'_>, v: &Value) -> Result<Option<(Arc<bela_polys::rings::PolyRing>, bool)>> {
    if matches!(v, Value::Shared(_) | Value::Foreign(_)) {
        if let Some(ring) = crate::ops::polys::ring_general14::snapshot(c, v)? {
            return Ok(Some((ring, false)));
        }
        if let Some(ring) = crate::ops::polys::field_general14::snapshot(c, v)? {
            return Ok(Some((ring, true)));
        }
    }
    match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let (r, field) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Some((r.clone(), *field)))
        }
        Value::Shared(object) => crate::ops::polys::parents::core(object),
        Value::Foreign(_) => c.host.poly_ring(v),
        _ => Ok(None),
    }
}

pub fn read_ring(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(match ring(c, value)? {
        Some((ring, field)) => Value::Ring(ring, field),
        None => Value::None,
    })
}

pub fn read_domain_snapshot(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(
        match crate::ops::polys::compound_domain_owned::snapshot(c, value)? {
            Some(domain) => Value::Domain(domain),
            None => Value::None,
        },
    )
}

// These observer entry points deliberately forward to the existing bodies.
// Typed Value storage/Host contracts are not retired until atomic N16.2.
pub fn domain(c: &Ctx<'_>, value: &Value) -> Result<Option<bela_polys::domain::Dom>> {
    c.domain(value)
}
pub fn polynomial(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<Option<(bela_polytools::poly::Poly, bool)>> {
    c.poly_of(value)
}
pub fn domain_matrix(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<Option<Arc<bela_polys::matrices::Rep>>> {
    c.domain_matrix(value)
}
pub fn groebner(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<crate::value::GroebnerValue>>> {
    c.groebner_basis(value)
}

use crate::runtime::host_polynomials::HostPolysExt as _;
use bela_core::{Error, Node};

pub trait CtxPolysExt {
    fn domain(&self, v: &Value) -> Result<Option<bela_polys::domain::Dom>>;
    fn poly_ring(&self, v: &Value) -> Result<Option<(Arc<bela_polys::rings::PolyRing>, bool)>>;
    fn domain_matrix(&self, v: &Value) -> Result<Option<Arc<bela_polys::matrices::Rep>>>;
    fn groebner_basis(&self, v: &Value) -> Result<Option<Arc<crate::value::GroebnerValue>>>;
    fn poly_of(&self, v: &Value) -> Result<Option<(bela_polytools::poly::Poly, bool)>>;
}
impl CtxPolysExt for Ctx<'_> {
    /// The polynomial domain `v` stands for: a domain value, or a host
    /// domain object (or one with `to_domain()`); None otherwise.
    #[inline(always)]
    fn domain(&self, v: &Value) -> Result<Option<bela_polys::domain::Dom>> {
        match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let d = crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Some(d.clone()))
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let (r, field) = crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Some(ring_domain(r, *field)))
            }
            Value::Payload(_) => {
                match crate::context_bridge::read(crate::context_bridge::POLYS_DOMAIN, self, v)? {
                    Value::Payload(__n16_payload_0)
                        if crate::models::transport::DOMAIN
                            .borrow(&__n16_payload_0)
                            .is_some() =>
                    {
                        let domain = crate::models::transport::DOMAIN
                            .borrow(&__n16_payload_0)
                            .expect("checked descriptor");
                        Ok(Some(domain.clone()))
                    }
                    Value::None => self.host.poly_domain(v),
                    _ => Err(Error::Type("invalid compound domain snapshot reply".into()).into()),
                }
            }

            Value::Shared(_) | Value::Foreign(_) => {
                if matches!(v, Value::Foreign(_))
                    && let Some(domain) = self.host.intrinsic_domain(v)?
                {
                    return Ok(Some(domain));
                }
                match self.poly_ring(v)? {
                    Some((ring, field)) => Ok(Some(ring_domain(&ring, field))),
                    None => self.host.poly_domain(v),
                }
            }
            v => self.host.poly_domain(v),
        }
    }
    /// A `PolyRing`/`FracField` value or host object: its ring and whether
    /// it is the field.
    #[inline(always)]
    fn poly_ring(&self, v: &Value) -> Result<Option<(Arc<bela_polys::rings::PolyRing>, bool)>> {
        match v {
            // Keep intrinsic records on their original allocation-free path.
            Value::Payload(__n16_payload_0)
                if crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let (r, field) = crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Some((r.clone(), *field)))
            }
            Value::Shared(_) | Value::Foreign(_) => {
                match crate::context_bridge::read(crate::context_bridge::POLYS_RING, self, v)? {
                    Value::Payload(__n16_payload_0)
                        if crate::models::transport::RING
                            .borrow(&__n16_payload_0)
                            .is_some() =>
                    {
                        let (ring, field) = crate::models::transport::RING
                            .borrow(&__n16_payload_0)
                            .expect("checked descriptor");
                        Ok(Some((ring.clone(), *field)))
                    }
                    Value::None => Ok(None),
                    _ => Err(Error::Type("invalid polynomial ring snapshot reply".into()).into()),
                }
            }
            _ => Ok(None),
        }
    }
    /// A `DomainMatrix` value or host object's representation.
    #[inline(always)]
    fn domain_matrix(&self, v: &Value) -> Result<Option<Arc<bela_polys::matrices::Rep>>> {
        match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let m = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Some(m.clone()))
            }
            Value::Foreign(_) => Ok(self.host.domain_matrix(v)?.map(Arc::new)),
            Value::Shared(_) if crate::object::instance::of(v).is_some() => {
                // Transient mathematical projection of a general slot owner;
                // its live representation remains the only authoritative store.
                let rep = crate::object::attr::get(self, v, "rep")?;
                self.host.matrix_rep(&rep)
            }
            _ => Ok(None),
        }
    }
    /// A Groebner basis value or a host's `GroebnerBasis` object.
    fn groebner_basis(&self, v: &Value) -> Result<Option<Arc<crate::value::GroebnerValue>>> {
        match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::GROEBNER
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let g = crate::models::transport::GROEBNER
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Some(g.clone()))
            }
            // A host's `GroebnerBasis` is a `Basic` (its node) or a host object.
            Value::Foreign(_) | Value::Expr(_) => self.host.groebner_basis(v),
            _ => Ok(None),
        }
    }
    /// A poly value or `Poly` expression as its native poly and whether it
    /// is a `PurePoly`; None for anything else.
    fn poly_of(&self, v: &Value) -> Result<Option<(bela_polytools::poly::Poly, bool)>> {
        Ok(match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let p = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some((p.poly.clone(), p.pure))
            }
            Value::Expr(e) if bela_core::is_poly_node(e) => Some((
                self.core.poly_of_node(e)?,
                matches!(e.node(), Node::Compound(bela_core::Compound::PurePoly, _)),
            )),
            // Retained metadata calls carry a runtime receiver. Project its
            // existing Basic node without knowing the runtime's Poly layout.
            _ => match self.host.basic_expr(v)? {
                Some(e) if bela_core::is_poly_node(&e) => Some((
                    self.core.poly_of_node(&e)?,
                    matches!(e.node(), Node::Compound(bela_core::Compound::PurePoly, _)),
                )),
                _ => None,
            },
        })
    }
}
/// The domain of a `PolyRing`/`FracField` (`R.to_domain()`).
pub fn ring_domain(r: &Arc<bela_polys::rings::PolyRing>, field: bool) -> bela_polys::domain::Dom {
    if field {
        bela_polys::domain::Dom::Frac(r.clone())
    } else {
        bela_polys::domain::Dom::Poly(r.clone())
    }
}
