//! Mathematical projection and native ownership of a compound domain carrier.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::attr;
use crate::ops::polys::compound_domain_owned as owned;
use crate::shared::Shared;
use crate::{Ctx, NativeHost, Value};
use std::sync::Arc;
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;

#[test]
fn carrier_retains_parent_and_definition_until_its_last_native_alias() {
    let c = Ctx::new(Context::global(), &NativeHost);
    for field in [false, true] {
        let parent = Shared::new("compound-domain-parent-token", ());
        let source = parent.object();
        let weak = source.downgrade();
        let core = bela_polys::rings::PolyRing::new(vec![], Dom::QQ);
        let core_weak = Arc::downgrade(&core);
        let definition = if field {
            Dom::Frac(core)
        } else {
            Dom::Poly(core)
        };
        let carrier = owned::value(definition, Value::Shared(source.clone())).unwrap();
        let alias = carrier.clone();
        drop(source);
        drop(parent);
        let projected = c.domain(&carrier).unwrap().unwrap();
        assert!(match &projected {
            Dom::Frac(_) => field,
            Dom::Poly(_) => !field,
            _ => false,
        });
        drop(projected);
        let logical = attr::get(&c, &carrier, if field { "field" } else { "ring" }).unwrap();
        assert!(matches!(logical, Value::Shared(_)));
        drop(logical);
        drop(carrier);
        assert!(weak.is_alive());
        assert!(core_weak.upgrade().is_some());
        drop(alias);
        assert!(!weak.is_alive());
        assert!(core_weak.upgrade().is_none());
    }
}

#[test]
fn carrier_exposes_its_parent_to_the_generic_trace_visitor() {
    let parent = Shared::new("compound-domain-trace-token", ()).object();
    let definition = Dom::Poly(bela_polys::rings::PolyRing::new(vec![], Dom::QQ));
    let value = owned::value(definition, Value::Shared(parent.clone())).unwrap();
    let Value::Payload(payload) = &value else {
        panic!("domain carrier")
    };
    let mut visits = 0;
    assert!((payload.descriptor().spec().trace_unique)(
        payload,
        &mut |value| {
            let Value::Shared(actual) = value else {
                panic!("logical parent")
            };
            assert!(actual.is(&parent));
            visits += 1;
            true
        }
    ));
    assert_eq!(visits, 1);
    assert!(!(payload.descriptor().spec().runtime_free)(payload));
}

#[test]
fn ground_domains_cannot_acquire_an_unrelated_logical_parent() {
    let error = owned::value(Dom::QQ, Value::int(1)).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("TypeError"));
}

#[test]
fn a_projected_coefficient_keeps_the_logical_parent_after_domain_release() {
    let c = Ctx::new(Context::global(), &NativeHost);
    for field in [false, true] {
        let parent = Shared::new("compound-domain-coefficient-parent", ()).object();
        let weak = parent.downgrade();
        let core = bela_polys::rings::PolyRing::new(vec![], Dom::QQ);
        crate::ops::polys::parents::remember_source(&core, field, &parent);
        let definition = if field {
            Dom::Frac(core)
        } else {
            Dom::Poly(core)
        };
        let carrier = owned::value(definition, Value::Shared(parent.clone())).unwrap();
        let projected = c.domain(&carrier).unwrap().unwrap();
        let element = Value::element(&projected, projected.zero());
        let __n16_source_92 = &element;
        let Some(data) = crate::models::transport::elem(&__n16_source_92) else {
            panic!("compound coefficient")
        };
        assert!(data.parent.as_ref().unwrap().is(&parent));
        drop(projected);
        drop(carrier);
        drop(parent);
        assert!(weak.is_alive());
        drop(element);
        assert!(!weak.is_alive());
    }
}

#[test]
fn shared_text_constructor_publishes_with_the_original_logical_parent() {
    use crate::object::{base, instance};
    for field in [false, true] {
        let c = Ctx::new(Context::global(), &NativeHost);
        let parent = if field {
            base::construct(
                &c,
                &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
                vec![Value::str("owned_text_x"), Value::Domain(Dom::QQ)],
                vec![],
            )
            .unwrap()
        } else {
            super::ring(&c, "owned_text_x")
        };
        let (core, _) = c.poly_ring(&parent).unwrap().unwrap();
        let definition = if field {
            Dom::Frac(core)
        } else {
            Dom::Poly(core)
        };
        let carrier = owned::value(definition, parent.clone()).unwrap();
        let args = crate::bind(
            &owned::ELEMENT_FROM_TEXT,
            vec![carrier, Value::str("owned_text_x + 1")],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        let element = owned::ELEMENT_FROM_TEXT.run(&c, &args).unwrap();
        assert!(instance::of(&element).is_some());
        assert!(c.host.same_object(
            &parent,
            &attr::get(&c, &element, if field { "field" } else { "ring" }).unwrap()
        ));
    }
}

#[test]
fn shared_text_constructor_keeps_intrinsic_domain_and_error_behavior() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let run = |domain, text| {
        let args = crate::bind(
            &owned::ELEMENT_FROM_TEXT,
            vec![domain, Value::str(text)],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        owned::ELEMENT_FROM_TEXT.run(&c, &args)
    };
    let value = run(Value::Domain(Dom::QQ), "1/2").unwrap();
    assert_eq!(value.py_str().unwrap(), "1/2");
    let error = run(Value::int(1), "1/2").unwrap_err();
    assert_eq!(crate::error_message(&error), "not a domain");
}

#[test]
fn carrier_uses_legacy_value_ancestry_without_a_constructible_record_class() {
    let c = Ctx::new(Context::global(), &NativeHost);
    for field in [false, true] {
        let core = bela_polys::rings::PolyRing::new(vec![], Dom::QQ);
        let definition = if field {
            Dom::Frac(core)
        } else {
            Dom::Poly(core)
        };
        let expected = Value::Domain(definition.clone());
        let parent = Shared::new("compound-metadata-parent", ()).object();
        let carrier = owned::value(definition, Value::Shared(parent)).unwrap();
        assert_eq!(carrier.builtin_type_name(), expected.builtin_type_name());
        assert_eq!(
            crate::object::value::mro(&carrier),
            crate::object::value::mro(&expected)
        );
        for (left, right) in [
            (&carrier, &expected),
            (&expected, &carrier),
            (&carrier, &carrier),
        ] {
            assert!(
                c.host
                    .truthy(&crate::object::compare::rich_equal(&c, left, right).unwrap())
                    .unwrap()
            );
            assert!(crate::object::compare::equal(&c, left, right).unwrap());
            assert!(
                !c.host
                    .truthy(&crate::object::compare::rich_not_equal(&c, left, right).unwrap())
                    .unwrap()
            );
        }
        let unequal = Value::Domain(Dom::ZZ);
        assert!(!crate::object::compare::equal(&c, &carrier, &unequal).unwrap());
        assert!(
            c.host
                .truthy(&crate::object::compare::rich_not_equal(&c, &carrier, &unequal).unwrap())
                .unwrap()
        );
    }
}

#[test]
fn an_escaping_domain_method_retains_the_parent_and_bound_carrier() {
    use crate::object::callable;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = Shared::new("compound-method-parent", ()).object();
    let weak = parent.downgrade();
    let definition = Dom::Poly(bela_polys::rings::PolyRing::new(vec![], Dom::QQ));
    let carrier = owned::value(definition, Value::Shared(parent.clone())).unwrap();
    let method = attr::get(&c, &carrier, "convert").unwrap();
    let (receiver, _) = callable::of(&method).expect("bound domain method");
    assert!(owned::DOMAIN.get(&receiver).is_some());
    drop(receiver);
    drop(carrier);
    drop(parent);
    assert!(weak.is_alive());
    drop(method);
    assert!(!weak.is_alive());
}

#[test]
fn carrier_parent_properties_are_live_without_mathematical_projection() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = super::ring(&c, "compound_live_property_x");
    let (core, _) = c.poly_ring(&parent).unwrap().unwrap();
    let carrier = owned::value(Dom::Poly(core), parent.clone()).unwrap();
    // No mathematical order can be decoded from this replacement. Reading
    // the source order property nevertheless returns it unchanged.
    attr::set(&c, &parent, "order", Value::str("opaque-order-marker")).unwrap();
    assert!(crate::native_eq(
        &attr::get(&c, &carrier, "order").unwrap(),
        &Value::str("opaque-order-marker")
    ));
    let zero = attr::get(&c, &carrier, "zero").unwrap();
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &zero, "ring").unwrap())
    );
}

#[test]
fn source_to_domain_retains_the_exact_parent_and_typed_parents_stay_intrinsic() {
    use crate::object::base;
    for field in [false, true] {
        let c = Ctx::new(Context::global(), &NativeHost);
        let spec = if field {
            &crate::ops::polys::field_general14::CLASS
        } else {
            &crate::ops::polys::ring_general14::CLASS
        };
        let parent = base::construct(
            &c,
            &Value::ClassIdentity(spec.identity()),
            vec![Value::str("owned_to_domain_x"), Value::Domain(Dom::QQ)],
            vec![],
        )
        .unwrap();
        let carrier = attr::call(&c, &parent, "to_domain", vec![]).unwrap();
        let retained = owned::DOMAIN.get(&carrier).expect("retained source domain");
        assert!(c.host.same_object(&retained.parent, &parent));
        let logical = attr::get(&c, &carrier, if field { "field" } else { "ring" }).unwrap();
        assert!(c.host.same_object(&logical, &parent));
        let projected = c.domain(&carrier).unwrap().unwrap();
        assert_eq!(&projected, &retained.definition);
        let (ring, _) = c.poly_ring(&parent).unwrap().unwrap();
        let typed = Value::Ring(ring, field);
        // Intrinsic ring values are mathematical carriers, not source
        // instances with an attribute dictionary. Their public operation
        // remains callable through the shared table.
        let op = if field {
            &crate::ops::polys::parent_methods::F_TO_DOMAIN
        } else {
            &crate::ops::polys::parent_methods::R_TO_DOMAIN
        };
        let domain = op
            .run(
                &c,
                &crate::bind(op, vec![typed], Vec::<(String, Value)>::new()).unwrap(),
            )
            .unwrap();
        assert!(bela_native_polys::models::transport::domain(&domain).is_some());
    }
}

#[test]
fn source_to_domain_calls_the_live_constructor_before_projecting_fields() {
    use std::sync::Mutex;
    struct ConstructorHost(Mutex<Vec<(String, String)>>);
    impl crate::Host for ConstructorHost {
        fn exports_containers(&self) -> bool {
            true
        }
        fn module_value(&self, module: &str, name: &str, _: Value) -> crate::Result<Value> {
            self.0.lock().unwrap().push((module.into(), name.into()));
            Ok(Value::Builtin("po3_domain_constructor"))
        }
        fn call_kw_preserving(
            &self,
            callable: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> crate::Result<Value> {
            assert!(matches!(callable, Value::Builtin("po3_domain_constructor")));
            assert_eq!(args.len(), 1);
            assert!(kwargs.is_empty());
            Ok(Value::str("constructor-result"))
        }
    }
    for field in [false, true] {
        let native = Ctx::new(Context::global(), &NativeHost);
        let spec = if field {
            &crate::ops::polys::field_general14::CLASS
        } else {
            &crate::ops::polys::ring_general14::CLASS
        };
        let parent = crate::object::base::construct(
            &native,
            &Value::ClassIdentity(spec.identity()),
            vec![
                Value::str("live_domain_constructor_x"),
                Value::Domain(Dom::QQ),
            ],
            vec![],
        )
        .unwrap();
        // The replacement constructor accepts the parent even when its fields
        // cannot currently be projected into a mathematical ring.
        attr::set(&native, &parent, "order", Value::str("unprojectable-order")).unwrap();
        let host = ConstructorHost(Mutex::new(vec![]));
        let c = Ctx::new(Context::global(), &host);
        // Invoke the shared body in this host's context. exports_containers
        // deliberately delegates attribute calls to the runtime; this host
        // supplies only the module-constructor protocol, not runtime views.
        let op = if field {
            &crate::ops::polys::parent_methods::F_TO_DOMAIN
        } else {
            &crate::ops::polys::parent_methods::R_TO_DOMAIN
        };
        let result = op
            .run(
                &c,
                &crate::bind(op, vec![parent], Vec::<(String, Value)>::new()).unwrap(),
            )
            .unwrap();
        assert!(crate::native_eq(&result, &Value::str("constructor-result")));
        assert_eq!(
            *host.0.lock().unwrap(),
            vec![(
                if field {
                    "sympy.polys.fields"
                } else {
                    "sympy.polys.rings"
                }
                .into(),
                if field {
                    "FractionField"
                } else {
                    "PolynomialRing"
                }
                .into(),
            )]
        );
    }
}

#[test]
fn domain_initializer_resolves_original_constructor_containers_in_the_owner() {
    let c = Ctx::new(Context::global(), &NativeHost);
    for field in [false, true] {
        let spec = if field {
            &crate::ops::polys::field_general14::CLASS
        } else {
            &crate::ops::polys::ring_general14::CLASS
        };
        let parent = crate::object::base::construct(
            &c,
            &Value::ClassIdentity(spec.identity()),
            vec![Value::str("initializer_parent_x"), Value::Domain(Dom::QQ)],
            vec![],
        )
        .unwrap();
        let run = |args, kwargs| {
            let op = &owned::INITIALIZER;
            let args = crate::bind(
                op,
                vec![
                    Value::str(if field { "Frac" } else { "Poly" }),
                    args,
                    kwargs,
                ],
                Vec::<(String, Value)>::new(),
            )
            .unwrap();
            op.run(&c, &args).unwrap()
        };
        for (args, kwargs) in [
            (Value::Tuple(vec![parent.clone()]), Value::None),
            (
                Value::Tuple(vec![]),
                Value::Dict(vec![(
                    Value::str(if field {
                        "domain_or_field"
                    } else {
                        "domain_or_ring"
                    }),
                    parent.clone(),
                )]),
            ),
            (
                Value::Tuple(vec![parent.clone(), Value::None, Value::None]),
                Value::None,
            ),
        ] {
            let value = run(args, kwargs);
            let carrier = owned::DOMAIN
                .get(&value)
                .expect("retained constructor initializer");
            assert!(c.host.same_object(&carrier.parent, &parent));
        }
        assert!(matches!(
            run(
                Value::Tuple(vec![parent.clone(), Value::str("y")]),
                Value::None
            ),
            Value::None
        ));
        assert!(matches!(
            run(Value::Tuple(vec![Value::Domain(Dom::QQ)]), Value::None),
            Value::None
        ));
    }
}
