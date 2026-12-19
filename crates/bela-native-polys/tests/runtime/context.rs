//! N16.1 readers use real descriptors and retain PO3 source state/leases.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, instance};
use crate::{Ctx, Host, NativeError, NativeHost, Result, Value};
use std::sync::{Arc, Mutex};
use bela_core::Context;
use bela_native_polys::runtime::{context as owner, host_polynomials as readers};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{domain::Dom, rings::PolyRing};

fn parent(c: &Ctx<'_>) -> Value {
    let spec = &crate::ops::polys::ring_general14::CLASS;
    let value = Value::Shared(instance::new(spec, spec.identity()).object());
    for (name, field) in [
        (
            "symbols",
            Value::Tuple(vec![Value::Expr(c.core.symbol("n16_x"))]),
        ),
        ("domain", Value::Domain(Dom::ZZ)),
        ("order", Value::Builtin("lex")),
        ("ngens", Value::int(1)),
        ("zero_monom", Value::Tuple(vec![Value::int(0)])),
        ("_hash", Value::int(17)),
    ] {
        attr::set(c, &value, name, field).unwrap();
    }
    value
}

#[test]
fn intrinsic_records_and_host_snapshots_share_storage_in_two_contexts() {
    for core in [Context::new(), Context::new()] {
        let c = Ctx::new(&core, &NativeHost);
        let ring = PolyRing::new(vec![], Dom::QQ);
        for field in [false, true] {
            let value = Value::Ring(ring.clone(), field);
            let (read, actual_field) = owner::ring(&c, &value).unwrap().unwrap();
            assert!(Arc::ptr_eq(&ring, &read));
            assert_eq!(actual_field, field);
            let __n16_source_49 =
                crate::context_bridge::read(crate::context_bridge::POLYS_RING, &c, &value).unwrap();
            let Some((read, actual_field)) = crate::models::transport::ring(&__n16_source_49)
            else {
                panic!("ring reader schema")
            };
            assert!(Arc::ptr_eq(&ring, &read));
            assert_eq!(*actual_field, field);
        }
        assert_eq!(
            owner::domain(&c, &Value::Domain(Dom::ZZ)).unwrap(),
            Some(Dom::ZZ)
        );
        assert!(owner::polynomial(&c, &Value::None).unwrap().is_none());
        assert!(owner::groebner(&c, &Value::None).unwrap().is_none());
        assert!(owner::domain_matrix(&c, &Value::None).unwrap().is_none());
        let storage = Arc::new(crate::dense_polynomial::DensePolynomialValue {
            rep: bela_polys::densebasic::Dmp::L(vec![]),
            lev: 0,
            dom: Dom::QQ,
            raw_rep: Some(Value::Tuple(vec![Value::int(9)])),
            source: Some(Value::str("retained-source")),
        });
        let value = Value::DensePolynomial(storage.clone());
        let actual = readers::dense_polynomial_snapshot(&NativeHost, &value)
            .unwrap()
            .unwrap();
        assert!(Arc::ptr_eq(&storage, &actual));
        assert!(crate::native_eq(
            actual.raw_rep.as_ref().unwrap(),
            storage.raw_rep.as_ref().unwrap()
        ));
        assert!(crate::native_eq(
            actual.source.as_ref().unwrap(),
            storage.source.as_ref().unwrap()
        ));
    }
}

#[test]
fn projection_lease_belongs_to_original_caller_context() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let value = parent(&c);
    let Value::Shared(shared) = &value else {
        unreachable!()
    };
    let weak = shared.downgrade();
    let (definition, false) = c.poly_ring(&value).unwrap().unwrap() else {
        panic!("ring")
    };
    drop(value);
    assert!(
        weak.upgrade().is_some(),
        "reader must retain source in the caller, not a temporary Ctx"
    );
    assert!(crate::ops::polys::parents::source_of(&definition, false).is_some());
    drop(c);
    assert!(
        weak.upgrade().is_none(),
        "bridge must not add a global strong parent owner"
    );
}

struct ForeignHost {
    calls: Mutex<Vec<&'static str>>,
}
impl Host for ForeignHost {
    fn general_instance(&self, _: &Value) -> Result<Option<crate::shared::SharedObject>> {
        self.calls.lock().unwrap().push("general_instance");
        Ok(None)
    }
    fn owner_service(
        &self,
        spec: &'static crate::payload::CapabilitySpec,
        arguments: &[Value],
    ) -> Option<Result<Value>> {
        if !std::ptr::eq(
            spec,
            &bela_native_polys::runtime::host_polynomials::POLY_RING,
        ) {
            return None;
        }
        self.calls.lock().unwrap().push("poly_ring");
        Some(Err(NativeError::Key {
            key: arguments[0].clone(),
            message: "same-host-error".into(),
        }))
    }
}
#[test]
fn foreign_fallback_order_and_error_object_are_preserved() {
    let core = Context::new();
    let host = ForeignHost {
        calls: Mutex::new(vec![]),
    };
    let c = Ctx::new(&core, &host);
    let original: Arc<dyn std::any::Any + Send + Sync> = Arc::new(17_u8);
    let value = Value::Foreign(original.clone());
    let Err(NativeError::Key {
        key: Value::Foreign(key),
        message,
    }) = c.poly_ring(&value)
    else {
        panic!("same foreign error packet")
    };
    assert!(Arc::ptr_eq(&original, &key));
    assert_eq!(message, "same-host-error");
    assert_eq!(
        *host.calls.lock().unwrap(),
        ["general_instance", "general_instance", "poly_ring"]
    );
}

#[test]
fn compound_domain_projection_keeps_parent_and_legacy_domain() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let parent = parent(&c);
    let (ring, false) = c.poly_ring(&parent).unwrap().unwrap() else {
        panic!("ring")
    };
    let domain = Dom::Poly(ring);
    let value =
        crate::ops::polys::compound_domain_owned::value(domain.clone(), parent.clone()).unwrap();
    assert_eq!(owner::domain(&c, &value).unwrap(), Some(domain.clone()));
    let __n16_source_181 =
        crate::context_bridge::read(crate::context_bridge::POLYS_DOMAIN, &c, &value).unwrap();
    let Some(actual) = crate::models::transport::domain(&__n16_source_181) else {
        panic!("domain reader schema")
    };
    assert_eq!(*actual, domain);
    // Do not replace the compound payload's source parent with a reconstruction.
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &value, "ring").unwrap())
    );
}

#[test]
fn passive_host_readers_decline_without_coercion() {
    let h = NativeHost;
    let v = Value::None;
    assert!(readers::domain_object(&h, &v).unwrap().is_none());
    assert!(readers::poly_domain(&h, &v).unwrap().is_none());
    assert!(readers::domain_element(&h, &v).unwrap().is_none());
    assert!(readers::poly_ring(&h, &v).unwrap().is_none());
    assert!(readers::agca_module(&h, &v).unwrap().is_none());
    assert!(readers::agca_element(&h, &v).unwrap().is_none());
    assert!(readers::agca_ideal(&h, &v).unwrap().is_none());
    assert!(
        readers::dense_polynomial_snapshot(&h, &v)
            .unwrap()
            .is_none()
    );
    assert!(readers::anp_value(&h, &v).unwrap().is_none());
    assert!(readers::puiseux_value(&h, &v).unwrap().is_none());
    assert!(readers::puiseux_ring(&h, &v).unwrap().is_none());
    assert!(readers::dense_fraction(&h, &v).unwrap().is_none());
    assert!(readers::groebner_basis(&h, &v).unwrap().is_none());
    assert!(
        readers::domain_element_in(&h, &v, &Dom::QQ)
            .unwrap()
            .is_none()
    );
}

#[test]
fn constant_domain_carriers_do_not_cache_compound_domains() {
    use crate::models::transport::DOMAIN;
    for domain in [Dom::ZZ, Dom::QQ] {
        let left = Value::Domain(domain.clone());
        let right = Value::Domain(domain.clone());
        assert!(Arc::ptr_eq(
            &DOMAIN.retain(&left).unwrap(),
            &DOMAIN.retain(&right).unwrap()
        ));
        for core in [Context::new(), Context::new()] {
            let c = Ctx::new(&core, &NativeHost);
            assert_eq!(c.domain(&left).unwrap(), Some(domain.clone()));
        }
    }
    let ring = PolyRing::new(vec![], Dom::QQ);
    let left = Value::Domain(Dom::Poly(ring.clone()));
    let right = Value::Domain(Dom::Poly(ring.clone()));
    assert!(!Arc::ptr_eq(
        &DOMAIN.retain(&left).unwrap(),
        &DOMAIN.retain(&right).unwrap()
    ));
    for value in [&left, &right] {
        let Dom::Poly(actual) = DOMAIN.get(value).unwrap() else {
            panic!("compound domain")
        };
        assert!(Arc::ptr_eq(&ring, actual));
    }
}

#[test]
fn owned_matrix_service_transfers_unique_storage_and_clones_shared_storage() {
    use bela_polys::matrices::{DMat, Rep};
    struct Reply {
        value: Mutex<Option<Value>>,
        shared: bool,
    }
    impl Host for Reply {
        fn owner_service(
            &self,
            spec: &'static crate::payload::CapabilitySpec,
            _: &[Value],
        ) -> Option<Result<Value>> {
            if !std::ptr::eq(spec, &readers::DOMAIN_MATRIX) {
                return None;
            }
            let mut value = self.value.lock().unwrap();
            Some(Ok(if self.shared {
                value.as_ref().unwrap().clone()
            } else {
                value.take().unwrap()
            }))
        }
    }
    fn storage(rep: &Rep) -> usize {
        let Rep::Dense(matrix) = rep else {
            panic!("dense matrix")
        };
        matrix.a.as_ptr() as usize
    }
    for shared in [false, true] {
        let rep = Rep::Dense(DMat::new(vec![vec![Dom::ZZ.one()]], 1, 1, Dom::ZZ));
        let original = storage(&rep);
        let host = Reply {
            value: Mutex::new(Some(Value::DomainMatrix(Arc::new(rep)))),
            shared,
        };
        let actual = readers::HostPolysExt::domain_matrix(&host, &Value::None)
            .unwrap()
            .unwrap();
        assert_eq!(actual.shape(), (1, 1));
        assert_eq!(actual.dom(), &Dom::ZZ);
        assert_eq!(storage(&actual) == original, !shared);
        if shared {
            let saved = host.value.lock().unwrap();
            let saved = crate::models::transport::domain_matrix(saved.as_ref().unwrap()).unwrap();
            assert_eq!(storage(&saved), original);
            assert_eq!(saved.shape(), actual.shape());
        }
    }
}
