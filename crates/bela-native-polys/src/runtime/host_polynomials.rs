//! Existing polynomial Host bodies behind an object-safe neutral override.
//! Native data is token-selected, never reconstructed from expressions.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::payload::{Attempt, CapabilitySpec};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Host, Result, Value, ValueExt};
use std::sync::Arc;
mod dto;
pub trait HostPolysExt: Host {
    /// Snapshot a DDM/SDM receiver; mutation remains a separate host service.
    fn matrix_rep(&self, v: &Value) -> Result<Option<Arc<bela_polys::matrices::Rep>>> {
        let arguments = [v.clone()];
        if let Some(out) = self.owner_service(&MATRIX_REP, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::matrix_rep(&out)
                        .expect("matrix service schema")
                        .clone(),
                )
            });
        }
        default_matrix_rep(v)
    }
    fn domain_matrix(&self, _v: &Value) -> Result<Option<bela_polys::matrices::Rep>> {
        let arguments = [_v.clone()];
        if let Some(out) = self.owner_service(&DOMAIN_MATRIX, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                // The reply is owned here. Transfer a unique snapshot rather
                // than cloning the whole matrix just to drop its carrier.
                // Shared Arcs still take the original clone path.
                Some(Arc::unwrap_or_clone(
                    crate::models::transport::DOMAIN_MATRIX
                        .into_arc(out)
                        .expect("matrix service schema"),
                ))
            });
        }
        default_domain_matrix(_v)
    }

    fn agca_element(&self, _value: &Value) -> Result<Option<Arc<crate::ModuleElementValue>>> {
        let arguments = vec![_value.clone()];
        if let Some(out) = self.owner_service(&AGCA_ELEMENT, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::agca_element(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_agca_element(_value)
    }
    /// The engine rank-one submodule carried by a host ideal.
    fn agca_ideal(&self, _value: &Value) -> Result<Option<Arc<crate::value::IdealValue>>> {
        let arguments = vec![_value.clone()];
        if let Some(out) = self.owner_service(&AGCA_IDEAL, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::agca_ideal(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_agca_ideal(_value)
    }
    /// The engine module carried by a host module object, without
    /// reconstructing its generators or losing its Groebner caches.
    fn agca_module(&self, _value: &Value) -> Result<Option<Arc<bela_polys::agca::Module>>> {
        let arguments = vec![_value.clone()];
        if let Some(out) = self.owner_service(&AGCA_MODULE, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::agca_module(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_agca_module(_value)
    }
    /// `QQ.algebraic_field(*exts)` for extensions that are host objects
    /// carrying more than their expression (an `AlgebraicNumber` with its
    /// alias); None for the engine's field of the sympified extensions.
    fn algebraic_field(&self, _exts: &[Value]) -> Result<Option<bela_polys::domain::Dom>> {
        let arguments = vec![Value::Tuple(_exts.to_vec())];
        if let Some(out) = self.owner_service(&ALGEBRAIC_FIELD, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::domain(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_algebraic_field(_exts)
    }
    /// `K.algebraic_field(*exts, alias=alias)` over `QQ` (or `ZZ`) or an
    /// algebraic field `k`, for a host whose extensions may be its own
    /// objects (an `AlgebraicNumber` with its alias); None for the
    /// engine's field of the sympified extensions.
    fn algebraic_field_over(
        &self,
        _k: &bela_polys::domain::Dom,
        _exts: &[Value],
        _alias: &Value,
    ) -> Result<Option<bela_polys::domain::Dom>> {
        let arguments = vec![
            Value::Domain(_k.clone()),
            Value::Tuple(_exts.to_vec()),
            _alias.clone(),
        ];
        if let Some(out) = self.owner_service(&ALGEBRAIC_FIELD_OVER, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::domain(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_algebraic_field_over(_k, _exts, _alias)
    }
    /// A standalone `ANP` (the value, or the host's object of that class).
    fn anp_value(&self, value: &Value) -> Result<Option<Arc<crate::ops::polys::anp::AnpValue>>> {
        let arguments = vec![value.clone()];
        if let Some(out) = self.owner_service(&ANP_VALUE, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::anp(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_anp_value(value)
    }
    /// Dense fraction data of a host DMF, without formatting it or
    /// interpreting its numerator and denominator as expressions.
    fn dense_fraction(
        &self,
        _value: &Value,
    ) -> Result<
        Option<(
            bela_polys::densebasic::Dmp,
            bela_polys::densebasic::Dmp,
            bela_polys::domain::Dom,
        )>,
    > {
        let arguments = vec![_value.clone()];
        if let Some(out) = self.owner_service(&DENSE_FRACTION, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    dto::DENSEFRACTION
                        .get(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_dense_fraction(_value)
    }
    /// Snapshot known dense-polynomial storage, never coerce an arbitrary object.
    fn dense_polynomial_snapshot(
        &self,
        value: &Value,
    ) -> Result<Option<Arc<crate::dense_polynomial::DensePolynomialValue>>> {
        let arguments = vec![value.clone()];
        if let Some(out) = self.owner_service(&DENSE_POLYNOMIAL_SNAPSHOT, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::dense_polynomial(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_dense_polynomial_snapshot(value)
    }
    /// The domain and value of a host domain element object (`PythonMPQ`,
    /// `ModularInteger`, `PolyElement`, an `mpf` as an element of
    /// `RR`, ...); None for any other value.
    fn domain_element(
        &self,
        v: &Value,
    ) -> Result<Option<(bela_polys::domain::Dom, bela_polys::domain::Coef)>> {
        let arguments = vec![v.clone()];
        if let Some(out) = self.owner_service(&DOMAIN_ELEMENT, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    dto::DOMAINCOEF
                        .get(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_domain_element(v)
    }
    /// The element of `k` a host object is, when the host's own type rule
    /// decides (the old polynomial rings' elements); None otherwise.
    fn domain_element_in(
        &self,
        _v: &Value,
        _k: &bela_polys::domain::Dom,
    ) -> Result<Option<bela_polys::domain::Coef>> {
        let arguments = vec![_v.clone(), Value::Domain(_k.clone())];
        if let Some(out) = self.owner_service(&DOMAIN_ELEMENT_IN, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(dto::COEF.get(&out).expect("owner service schema").clone())
            });
        }
        default_domain_element_in(_v, _k)
    }
    fn domain_object(&self, _value: &Value) -> Result<Option<bela_polys::domain::Dom>> {
        let arguments = vec![_value.clone()];
        if let Some(out) = self.owner_service(&DOMAIN_OBJECT, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::domain(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_domain_object(_value)
    }
    /// A host's `GroebnerBasis` object as its basis (None for any other
    /// value).
    fn groebner_basis(&self, _v: &Value) -> Result<Option<Arc<crate::value::GroebnerValue>>> {
        let arguments = vec![_v.clone()];
        if let Some(out) = self.owner_service(&GROEBNER_BASIS, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::groebner(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_groebner_basis(_v)
    }
    /// Closed intrinsic domain codec, with the same eligibility as ordinary
    /// argument conversion. No class, attribute or coercion callbacks.
    fn intrinsic_domain(&self, _value: &Value) -> Result<Option<bela_polys::domain::Dom>> {
        let arguments = vec![_value.clone()];
        if let Some(out) = self.owner_service(&INTRINSIC_DOMAIN, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::domain(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_intrinsic_domain(_value)
    }
    /// A host domain object itself (not a proxy's to_domain protocol).
    /// Materialize one passive wrapper, retaining it for results sharing a domain.
    fn own_domain(&self, domain: bela_polys::domain::Dom) -> Result<Value> {
        let arguments = vec![Value::Domain(domain.clone())];
        if let Some(out) = self.owner_service(&OWN_DOMAIN, &arguments) {
            let out = out?;
            return Ok(out);
        }
        default_own_domain(domain)
    }
    fn own_polynomial_record(&self, poly: bela_polytools::poly::Poly) -> Result<Value> {
        let arguments = vec![Value::poly(poly.clone(), false)];
        if let Some(out) = self.owner_service(&OWN_POLYNOMIAL_RECORD, &arguments) {
            let out = out?;
            return Ok(out);
        }
        default_own_polynomial_record(poly)
    }
    /// The polys domain a host object stands for (a `Domain`, or an object
    /// with `to_domain()`), for the `domain` option; None for any other
    /// value (natively a domain is named by a string).
    fn poly_domain(&self, _v: &Value) -> Result<Option<bela_polys::domain::Dom>> {
        let arguments = vec![_v.clone()];
        if let Some(out) = self.owner_service(&POLY_DOMAIN, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::domain(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_poly_domain(_v)
    }
    /// The ring of a host `PolyRing`/`FracField` object (and whether it
    /// is the field); None for any other value.
    fn poly_ring(
        &self,
        value: &Value,
    ) -> Result<Option<(Arc<bela_polys::rings::PolyRing>, bool)>> {
        let arguments = vec![value.clone()];
        if let Some(out) = self.owner_service(&POLY_RING, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::ring(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_poly_ring(value)
    }
    /// Own the raw polynomial record used by binding constructors. A runtime
    /// only wraps its storage; no class constructor or math callback runs.
    /// Project an opaque polynomial storage wrapper (not a public constructor).
    fn polynomial_record(&self, value: &Value) -> Result<Option<bela_polytools::poly::Poly>> {
        let arguments = vec![value.clone()];
        if let Some(out) = self.owner_service(&POLYNOMIAL_RECORD, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::poly(&out)
                        .expect("polynomial record service schema")
                        .poly
                        .clone(),
                )
            });
        }
        default_polynomial_record(value)
    }
    fn puiseux_ring(&self, value: &Value) -> Result<Option<Arc<bela_polys::rings::PolyRing>>> {
        let arguments = vec![value.clone()];
        if let Some(out) = self.owner_service(&PUISEUX_RING, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::puiseux_ring(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_puiseux_ring(value)
    }
    /// A known Puiseux polynomial snapshot, never arbitrary coercion.
    fn puiseux_value(
        &self,
        value: &Value,
    ) -> Result<Option<Arc<crate::ops::polys::ring_series::PuiseuxValue>>> {
        let arguments = vec![value.clone()];
        if let Some(out) = self.owner_service(&PUISEUX_VALUE, &arguments) {
            let out = out?;
            return Ok(if matches!(out, Value::None) {
                None
            } else {
                Some(
                    crate::models::transport::puiseux(&out)
                        .expect("owner service schema")
                        .clone(),
                )
            });
        }
        default_puiseux_value(value)
    }
    /// An isolating interval of `rootisolation` (`blackbox=True`): the
    /// host's `RealInterval`/`ComplexInterval` object; natively its
    /// `as_tuple()` (`(a, b)`, or `((ax, ay), (bx, by))`).
    fn root_interval(&self, i: bela_polys_roots::RootInterval) -> Result<Value> {
        let arguments = vec![dto::ROOTINTERVAL.value(Arc::new(i.clone()))];
        if let Some(out) = self.owner_service(&ROOT_INTERVAL, &arguments) {
            let out = out?;
            return Ok(out);
        }
        default_root_interval(i)
    }
}
impl<H: Host + ?Sized> HostPolysExt for H {}
pub fn default_agca_element(_value: &Value) -> Result<Option<Arc<crate::ModuleElementValue>>> {
    Ok(None)
}
pub fn default_agca_ideal(_value: &Value) -> Result<Option<Arc<crate::value::IdealValue>>> {
    Ok(None)
}
pub fn default_agca_module(_value: &Value) -> Result<Option<Arc<bela_polys::agca::Module>>> {
    Ok(None)
}
pub fn default_algebraic_field(_exts: &[Value]) -> Result<Option<bela_polys::domain::Dom>> {
    Ok(None)
}
pub fn default_algebraic_field_over(
    _k: &bela_polys::domain::Dom,
    _exts: &[Value],
    _alias: &Value,
) -> Result<Option<bela_polys::domain::Dom>> {
    Ok(None)
}
pub fn default_anp_value(value: &Value) -> Result<Option<Arc<crate::ops::polys::anp::AnpValue>>> {
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let f = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(f.clone())
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::ops::polys::anp::element_snapshot(&element.dom, &element.coef)
        }
        _ => None,
    })
}
pub fn default_dense_fraction(
    _value: &Value,
) -> Result<
    Option<(
        bela_polys::densebasic::Dmp,
        bela_polys::densebasic::Dmp,
        bela_polys::domain::Dom,
    )>,
> {
    Ok(None)
}
pub fn default_dense_polynomial_snapshot(
    value: &Value,
) -> Result<Option<Arc<crate::dense_polynomial::DensePolynomialValue>>> {
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let f = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(f.clone())
        }
        _ => None,
    })
}
pub fn default_domain_element(
    v: &Value,
) -> Result<Option<(bela_polys::domain::Dom, bela_polys::domain::Coef)>> {
    crate::ops::polys::element_state::read(v)
}
pub fn default_domain_element_in(
    _v: &Value,
    _k: &bela_polys::domain::Dom,
) -> Result<Option<bela_polys::domain::Coef>> {
    Ok(None)
}
pub fn default_domain_object(_value: &Value) -> Result<Option<bela_polys::domain::Dom>> {
    Ok(None)
}
pub fn default_groebner_basis(_v: &Value) -> Result<Option<Arc<crate::value::GroebnerValue>>> {
    Ok(None)
}
pub fn default_intrinsic_domain(_value: &Value) -> Result<Option<bela_polys::domain::Dom>> {
    Ok(None)
}
pub fn default_own_domain(domain: bela_polys::domain::Dom) -> Result<Value> {
    Ok(Value::Domain(domain))
}
pub fn default_own_polynomial_record(poly: bela_polytools::poly::Poly) -> Result<Value> {
    Ok(Value::poly(poly, false))
}
pub fn default_poly_domain(_v: &Value) -> Result<Option<bela_polys::domain::Dom>> {
    Ok(None)
}
pub fn default_poly_ring(
    value: &Value,
) -> Result<Option<(Arc<bela_polys::rings::PolyRing>, bool)>> {
    if let Value::Shared(object) = value {
        return crate::ops::polys::parents::core(object);
    }
    Ok(None)
}
pub fn default_polynomial_record(value: &Value) -> Result<Option<bela_polytools::poly::Poly>> {
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(p.poly.clone())
        }
        _ => None,
    })
}
pub fn default_puiseux_ring(value: &Value) -> Result<Option<Arc<bela_polys::rings::PolyRing>>> {
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let r = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(r.clone())
        }
        _ => None,
    })
}
pub fn default_puiseux_value(
    value: &Value,
) -> Result<Option<Arc<crate::ops::polys::ring_series::PuiseuxValue>>> {
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(p.clone())
        }
        _ => None,
    })
}
pub fn default_root_interval(i: bela_polys_roots::RootInterval) -> Result<Value> {
    let q = |x: num_rational::BigRational| {
        Value::element(
            &bela_polys::domain::Dom::QQ,
            bela_polys::domain::Coef::Rat(x),
        )
    };
    Ok(match i {
        bela_polys_roots::RootInterval::Real(r) => {
            let (a, b) = r.as_tuple();
            Value::Tuple(vec![q(a), q(b)])
        }
        bela_polys_roots::RootInterval::Complex(c) => {
            let ((ax, ay), (bx, by)) = c.as_tuple();
            Value::Tuple(vec![
                Value::Tuple(vec![q(ax), q(ay)]),
                Value::Tuple(vec![q(bx), q(by)]),
            ])
        }
    })
}
pub static AGCA_ELEMENT: CapabilitySpec = CapabilitySpec {
    key: "polys.host.agca_element",
    native: |_, _, arguments| {
        let _value = &arguments[0];
        let out = default_agca_element(_value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::AgcaElement(out),
            None => Value::None,
        }))
    },
};
pub static AGCA_IDEAL: CapabilitySpec = CapabilitySpec {
    key: "polys.host.agca_ideal",
    native: |_, _, arguments| {
        let _value = &arguments[0];
        let out = default_agca_ideal(_value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::AgcaIdeal(out),
            None => Value::None,
        }))
    },
};
pub static AGCA_MODULE: CapabilitySpec = CapabilitySpec {
    key: "polys.host.agca_module",
    native: |_, _, arguments| {
        let _value = &arguments[0];
        let out = default_agca_module(_value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::AgcaModule(out),
            None => Value::None,
        }))
    },
};
pub static ALGEBRAIC_FIELD: CapabilitySpec = CapabilitySpec {
    key: "polys.host.algebraic_field",
    native: |_, _, arguments| {
        let _exts = {
            let Value::Tuple(items) = &arguments[0] else {
                unreachable!("service shape")
            };
            items.as_slice()
        };
        let out = default_algebraic_field(_exts)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Domain(out),
            None => Value::None,
        }))
    },
};
pub static ALGEBRAIC_FIELD_OVER: CapabilitySpec = CapabilitySpec {
    key: "polys.host.algebraic_field_over",
    native: |_, _, arguments| {
        let _k = crate::models::transport::domain(&arguments[0]).expect("domain service shape");
        let _exts = {
            let Value::Tuple(items) = &arguments[1] else {
                unreachable!("service shape")
            };
            items.as_slice()
        };
        let _alias = &arguments[2];
        let out = default_algebraic_field_over(_k, _exts, _alias)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Domain(out),
            None => Value::None,
        }))
    },
};
pub static ANP_VALUE: CapabilitySpec = CapabilitySpec {
    key: "polys.host.anp_value",
    native: |_, _, arguments| {
        let value = &arguments[0];
        let out = default_anp_value(value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Anp(out),
            None => Value::None,
        }))
    },
};
pub static DENSE_FRACTION: CapabilitySpec = CapabilitySpec {
    key: "polys.host.dense_fraction",
    native: |_, _, arguments| {
        let _value = &arguments[0];
        let out = default_dense_fraction(_value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => dto::DENSEFRACTION.value(Arc::new(out)),
            None => Value::None,
        }))
    },
};
pub static DENSE_POLYNOMIAL_SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "polys.host.dense_polynomial_snapshot",
    native: |_, _, arguments| {
        let value = &arguments[0];
        let out = default_dense_polynomial_snapshot(value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::DensePolynomial(out),
            None => Value::None,
        }))
    },
};
pub static DOMAIN_ELEMENT: CapabilitySpec = CapabilitySpec {
    key: "polys.host.domain_element",
    native: |_, _, arguments| {
        let v = &arguments[0];
        let out = default_domain_element(v)?;
        Ok(Attempt::Handled(match out {
            Some(out) => dto::DOMAINCOEF.value(Arc::new(out)),
            None => Value::None,
        }))
    },
};
pub static DOMAIN_ELEMENT_IN: CapabilitySpec = CapabilitySpec {
    key: "polys.host.domain_element_in",
    native: |_, _, arguments| {
        let _v = &arguments[0];
        let _k = crate::models::transport::domain(&arguments[1]).expect("domain service shape");
        let out = default_domain_element_in(_v, _k)?;
        Ok(Attempt::Handled(match out {
            Some(out) => dto::COEF.value(Arc::new(out)),
            None => Value::None,
        }))
    },
};
pub static DOMAIN_OBJECT: CapabilitySpec = CapabilitySpec {
    key: "polys.host.domain_object",
    native: |_, _, arguments| {
        let _value = &arguments[0];
        let out = default_domain_object(_value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Domain(out),
            None => Value::None,
        }))
    },
};
pub static GROEBNER_BASIS: CapabilitySpec = CapabilitySpec {
    key: "polys.host.groebner_basis",
    native: |_, _, arguments| {
        let _v = &arguments[0];
        let out = default_groebner_basis(_v)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Groebner(out),
            None => Value::None,
        }))
    },
};
pub static INTRINSIC_DOMAIN: CapabilitySpec = CapabilitySpec {
    key: "polys.host.intrinsic_domain",
    native: |_, _, arguments| {
        let _value = &arguments[0];
        let out = default_intrinsic_domain(_value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Domain(out),
            None => Value::None,
        }))
    },
};
pub static OWN_DOMAIN: CapabilitySpec = CapabilitySpec {
    key: "polys.host.own_domain",
    native: |_, _, arguments| {
        let domain = crate::models::transport::domain(&arguments[0])
            .expect("domain service schema")
            .clone();
        let out = default_own_domain(domain)?;
        Ok(Attempt::Handled(out))
    },
};
pub static OWN_POLYNOMIAL_RECORD: CapabilitySpec = CapabilitySpec {
    key: "polys.host.own_polynomial_record",
    native: |_, _, arguments| {
        let poly = crate::models::transport::poly(&arguments[0])
            .expect("polynomial record service schema")
            .poly
            .clone();
        let out = default_own_polynomial_record(poly)?;
        Ok(Attempt::Handled(out))
    },
};
pub static POLY_DOMAIN: CapabilitySpec = CapabilitySpec {
    key: "polys.host.poly_domain",
    native: |_, _, arguments| {
        let _v = &arguments[0];
        let out = default_poly_domain(_v)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Domain(out),
            None => Value::None,
        }))
    },
};
pub static POLY_RING: CapabilitySpec = CapabilitySpec {
    key: "polys.host.poly_ring",
    native: |_, _, arguments| {
        let value = &arguments[0];
        let out = default_poly_ring(value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => {
                let (ring, field) = out;
                Value::Ring(ring, field)
            }
            None => Value::None,
        }))
    },
};
pub static POLYNOMIAL_RECORD: CapabilitySpec = CapabilitySpec {
    key: "polys.host.polynomial_record",
    native: |_, _, arguments| {
        let value = &arguments[0];
        let out = default_polynomial_record(value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::poly(out, false),
            None => Value::None,
        }))
    },
};
pub static PUISEUX_RING: CapabilitySpec = CapabilitySpec {
    key: "polys.host.puiseux_ring",
    native: |_, _, arguments| {
        let value = &arguments[0];
        let out = default_puiseux_ring(value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::PuiseuxRing(out),
            None => Value::None,
        }))
    },
};
pub static PUISEUX_VALUE: CapabilitySpec = CapabilitySpec {
    key: "polys.host.puiseux_value",
    native: |_, _, arguments| {
        let value = &arguments[0];
        let out = default_puiseux_value(value)?;
        Ok(Attempt::Handled(match out {
            Some(out) => Value::Puiseux(out),
            None => Value::None,
        }))
    },
};
pub static ROOT_INTERVAL: CapabilitySpec = CapabilitySpec {
    key: "polys.host.root_interval",
    native: |_, _, arguments| {
        let i = dto::ROOTINTERVAL
            .get(&arguments[0])
            .expect("owner service schema")
            .clone();
        let out = default_root_interval(i)?;
        Ok(Attempt::Handled(out))
    },
};
pub fn decode_agca_element_arguments(arguments: &[Value]) -> (&Value,) {
    let _value = &arguments[0];
    (_value,)
}
pub fn encode_agca_element_result(out: Option<Arc<crate::ModuleElementValue>>) -> Value {
    match out {
        Some(out) => Value::AgcaElement(out),
        None => Value::None,
    }
}
pub fn decode_agca_ideal_arguments(arguments: &[Value]) -> (&Value,) {
    let _value = &arguments[0];
    (_value,)
}
pub fn encode_agca_ideal_result(out: Option<Arc<crate::value::IdealValue>>) -> Value {
    match out {
        Some(out) => Value::AgcaIdeal(out),
        None => Value::None,
    }
}
pub fn decode_agca_module_arguments(arguments: &[Value]) -> (&Value,) {
    let _value = &arguments[0];
    (_value,)
}
pub fn encode_agca_module_result(out: Option<Arc<bela_polys::agca::Module>>) -> Value {
    match out {
        Some(out) => Value::AgcaModule(out),
        None => Value::None,
    }
}
pub fn decode_algebraic_field_arguments(arguments: &[Value]) -> (&[Value],) {
    let _exts = {
        let Value::Tuple(items) = &arguments[0] else {
            unreachable!("service shape")
        };
        items.as_slice()
    };
    (_exts,)
}
pub fn encode_algebraic_field_result(out: Option<bela_polys::domain::Dom>) -> Value {
    match out {
        Some(out) => Value::Domain(out),
        None => Value::None,
    }
}
pub fn decode_algebraic_field_over_arguments(
    arguments: &[Value],
) -> (&bela_polys::domain::Dom, &[Value], &Value) {
    let _k = crate::models::transport::domain(&arguments[0]).expect("domain service shape");
    let _exts = {
        let Value::Tuple(items) = &arguments[1] else {
            unreachable!("service shape")
        };
        items.as_slice()
    };
    let _alias = &arguments[2];
    (_k, _exts, _alias)
}
pub fn encode_algebraic_field_over_result(out: Option<bela_polys::domain::Dom>) -> Value {
    match out {
        Some(out) => Value::Domain(out),
        None => Value::None,
    }
}
pub fn decode_anp_value_arguments(arguments: &[Value]) -> (&Value,) {
    let value = &arguments[0];
    (value,)
}
pub fn encode_anp_value_result(out: Option<Arc<crate::ops::polys::anp::AnpValue>>) -> Value {
    match out {
        Some(out) => Value::Anp(out),
        None => Value::None,
    }
}
pub fn decode_dense_fraction_arguments(arguments: &[Value]) -> (&Value,) {
    let _value = &arguments[0];
    (_value,)
}
pub fn encode_dense_fraction_result(
    out: Option<(
        bela_polys::densebasic::Dmp,
        bela_polys::densebasic::Dmp,
        bela_polys::domain::Dom,
    )>,
) -> Value {
    match out {
        Some(out) => dto::DENSEFRACTION.value(Arc::new(out)),
        None => Value::None,
    }
}
pub fn decode_dense_polynomial_snapshot_arguments(arguments: &[Value]) -> (&Value,) {
    let value = &arguments[0];
    (value,)
}
pub fn encode_dense_polynomial_snapshot_result(
    out: Option<Arc<crate::dense_polynomial::DensePolynomialValue>>,
) -> Value {
    match out {
        Some(out) => Value::DensePolynomial(out),
        None => Value::None,
    }
}
pub fn decode_domain_element_arguments(arguments: &[Value]) -> (&Value,) {
    let v = &arguments[0];
    (v,)
}
pub fn encode_domain_element_result(
    out: Option<(bela_polys::domain::Dom, bela_polys::domain::Coef)>,
) -> Value {
    match out {
        Some(out) => dto::DOMAINCOEF.value(Arc::new(out)),
        None => Value::None,
    }
}
pub fn decode_domain_element_in_arguments(
    arguments: &[Value],
) -> (&Value, &bela_polys::domain::Dom) {
    let _v = &arguments[0];
    let _k = crate::models::transport::domain(&arguments[1]).expect("domain service shape");
    (_v, _k)
}
pub fn encode_domain_element_in_result(out: Option<bela_polys::domain::Coef>) -> Value {
    match out {
        Some(out) => dto::COEF.value(Arc::new(out)),
        None => Value::None,
    }
}
pub fn decode_domain_object_arguments(arguments: &[Value]) -> (&Value,) {
    let _value = &arguments[0];
    (_value,)
}
pub fn encode_domain_object_result(out: Option<bela_polys::domain::Dom>) -> Value {
    match out {
        Some(out) => Value::Domain(out),
        None => Value::None,
    }
}
pub fn decode_groebner_basis_arguments(arguments: &[Value]) -> (&Value,) {
    let _v = &arguments[0];
    (_v,)
}
pub fn encode_groebner_basis_result(out: Option<Arc<crate::value::GroebnerValue>>) -> Value {
    match out {
        Some(out) => Value::Groebner(out),
        None => Value::None,
    }
}
pub fn decode_intrinsic_domain_arguments(arguments: &[Value]) -> (&Value,) {
    let _value = &arguments[0];
    (_value,)
}
pub fn encode_intrinsic_domain_result(out: Option<bela_polys::domain::Dom>) -> Value {
    match out {
        Some(out) => Value::Domain(out),
        None => Value::None,
    }
}
pub fn decode_own_domain_arguments(arguments: &[Value]) -> (bela_polys::domain::Dom,) {
    let domain = crate::models::transport::domain(&arguments[0])
        .expect("domain service schema")
        .clone();
    (domain,)
}
pub fn encode_own_domain_result(out: Value) -> Value {
    out
}
pub fn decode_own_polynomial_record_arguments(
    arguments: &[Value],
) -> (bela_polytools::poly::Poly,) {
    let poly = crate::models::transport::poly(&arguments[0])
        .expect("polynomial record service schema")
        .poly
        .clone();
    (poly,)
}
pub fn encode_own_polynomial_record_result(out: Value) -> Value {
    out
}
pub fn decode_poly_domain_arguments(arguments: &[Value]) -> (&Value,) {
    let _v = &arguments[0];
    (_v,)
}
pub fn encode_poly_domain_result(out: Option<bela_polys::domain::Dom>) -> Value {
    match out {
        Some(out) => Value::Domain(out),
        None => Value::None,
    }
}
pub fn decode_poly_ring_arguments(arguments: &[Value]) -> (&Value,) {
    let value = &arguments[0];
    (value,)
}
pub fn encode_poly_ring_result(out: Option<(Arc<bela_polys::rings::PolyRing>, bool)>) -> Value {
    match out {
        Some(out) => {
            let (ring, field) = out;
            Value::Ring(ring, field)
        }
        None => Value::None,
    }
}
pub fn decode_polynomial_record_arguments(arguments: &[Value]) -> (&Value,) {
    let value = &arguments[0];
    (value,)
}
pub fn encode_polynomial_record_result(out: Option<bela_polytools::poly::Poly>) -> Value {
    match out {
        Some(out) => Value::poly(out, false),
        None => Value::None,
    }
}
pub fn decode_puiseux_ring_arguments(arguments: &[Value]) -> (&Value,) {
    let value = &arguments[0];
    (value,)
}
pub fn encode_puiseux_ring_result(out: Option<Arc<bela_polys::rings::PolyRing>>) -> Value {
    match out {
        Some(out) => Value::PuiseuxRing(out),
        None => Value::None,
    }
}
pub fn decode_puiseux_value_arguments(arguments: &[Value]) -> (&Value,) {
    let value = &arguments[0];
    (value,)
}
pub fn encode_puiseux_value_result(
    out: Option<Arc<crate::ops::polys::ring_series::PuiseuxValue>>,
) -> Value {
    match out {
        Some(out) => Value::Puiseux(out),
        None => Value::None,
    }
}
pub fn decode_root_interval_arguments(arguments: &[Value]) -> (bela_polys_roots::RootInterval,) {
    let i = dto::ROOTINTERVAL
        .get(&arguments[0])
        .expect("owner service schema")
        .clone();
    (i,)
}
pub fn encode_root_interval_result(out: Value) -> Value {
    out
}

use bela_polys::{
    domain::{Coef, Dom},
    rings::PolyRing,
};
macro_rules! reader {
    ($name:ident, $data:ty) => {
        pub fn $name<H: Host + ?Sized>(host: &H, value: &Value) -> Result<Option<$data>> {
            host.$name(value)
        }
    };
}
reader!(domain_object, Dom);
reader!(poly_domain, Dom);
reader!(domain_element, (Dom, Coef));
reader!(poly_ring, (Arc<PolyRing>, bool));
reader!(agca_module, Arc<bela_polys::agca::Module>);
reader!(agca_element, Arc<crate::ModuleElementValue>);
reader!(agca_ideal, Arc<crate::value::IdealValue>);
reader!(
    dense_polynomial_snapshot,
    Arc<crate::dense_polynomial::DensePolynomialValue>
);
reader!(anp_value, Arc<crate::ops::polys::anp::AnpValue>);
reader!(
    puiseux_value,
    Arc<crate::ops::polys::ring_series::PuiseuxValue>
);
reader!(puiseux_ring, Arc<PolyRing>);
reader!(
    dense_fraction,
    (
        bela_polys::densebasic::Dmp,
        bela_polys::densebasic::Dmp,
        Dom
    )
);
reader!(groebner_basis, Arc<crate::value::GroebnerValue>);

pub fn domain_element_in<H: Host + ?Sized>(
    host: &H,
    value: &Value,
    domain: &Dom,
) -> Result<Option<Coef>> {
    host.domain_element_in(value, domain)
}
pub fn default_matrix_rep(v: &Value) -> Result<Option<Arc<bela_polys::matrices::Rep>>> {
    Ok(match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(m.clone())
        }
        _ => {
            return crate::ops::polys::matrix_model_snapshot10::snapshot(
                &crate::protocols::native_ctx(),
                v,
            );
        }
    })
}
pub fn default_domain_matrix(_v: &Value) -> Result<Option<bela_polys::matrices::Rep>> {
    Ok(None)
}
pub static MATRIX_REP: CapabilitySpec = CapabilitySpec {
    key: "polys.host.matrix_rep",
    native: |_, _, args| {
        Ok(Attempt::Handled(encode_matrix_rep(default_matrix_rep(
            &args[0],
        )?)?))
    },
};
pub fn encode_matrix_rep(result: Option<Arc<bela_polys::matrices::Rep>>) -> Result<Value> {
    Ok(match result {
        None => Value::None,
        Some(result) => Value::MatrixRep(result),
    })
}
pub static DOMAIN_MATRIX: CapabilitySpec = CapabilitySpec {
    key: "polys.host.domain_matrix",
    native: |_, _, args| {
        Ok(Attempt::Handled(encode_domain_matrix(
            default_domain_matrix(&args[0])?,
        )?))
    },
};
pub fn encode_domain_matrix(result: Option<bela_polys::matrices::Rep>) -> Result<Value> {
    Ok(match result {
        None => Value::None,
        Some(result) => Value::DomainMatrix(Arc::new(result)),
    })
}
