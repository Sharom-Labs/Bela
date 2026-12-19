//! Source-family factory publication, exercised without a Python runtime.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, instance, slot};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::Dom;

#[test]
fn source_factories_publish_the_coupled_records_and_keep_generator_parents() {
    use crate::ops::polys::rings;
    use bela_native_polys::ops::slim_po3_factories as factory;
    for (descriptor, signature, field, nested) in [
        (&factory::RING, &rings::RING, false, false),
        (&factory::XRING, &rings::XRING, false, true),
        (&factory::FIELD, &rings::FIELD, true, false),
        (&factory::XFIELD, &rings::XFIELD, true, true),
    ] {
        let c = Ctx::new(Context::global(), &NativeHost);
        let args = crate::bind(
            signature,
            vec![Value::str("x"), Value::Domain(Dom::QQ)],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        assert_eq!(descriptor.text_signature(), signature.text_signature());
        let output = descriptor.run(&c, &args).unwrap();
        let parent = slot::get_item(&c, &output, &Value::int(0)).unwrap();
        assert!(instance::of(&parent).is_some());
        let tail = slot::get_item(&c, &output, &Value::int(1)).unwrap();
        let generator = if nested {
            slot::get_item(&c, &tail, &Value::int(0)).unwrap()
        } else {
            tail
        };
        assert!(instance::of(&generator).is_some());
        let owner = attr::get(&c, &generator, if field { "field" } else { "ring" }).unwrap();
        assert!(c.host.same_object(&parent, &owner));
    }
}

#[test]
fn source_injected_factories_pass_the_original_records_to_the_host() {
    use crate::ops::polys::rings;
    use crate::{Host, op::Kernel};
    use std::cell::RefCell;
    use bela_native_polys::ops::slim_po3_factories as factory;
    #[derive(Default)]
    struct Namespace(RefCell<Vec<String>>, RefCell<Vec<Value>>);
    impl Host for Namespace {
        fn pollute(&self, names: &[String], values: Vec<Value>) -> crate::Result<()> {
            *self.0.borrow_mut() = names.to_vec();
            *self.1.borrow_mut() = values;
            Ok(())
        }
    }
    for (kernel, signature, field) in [
        (factory::vring as Kernel, &rings::VRING, false),
        (factory::vfield as Kernel, &rings::VFIELD, true),
    ] {
        let namespace = Namespace::default();
        let c = Ctx::new(Context::global(), &namespace);
        let args = crate::bind(
            signature,
            vec![Value::str("x,y"), Value::Domain(Dom::QQ)],
            Vec::<(String, Value)>::new(),
        )
        .unwrap();
        let parent = kernel(&c, &args).unwrap();
        assert!(instance::of(&parent).is_some());
        assert_eq!(&*namespace.0.borrow(), &["x", "y"]);
        let values = namespace.1.borrow().clone();
        assert_eq!(values.len(), 2);
        for generator in values {
            assert!(instance::of(&generator).is_some());
            let owner = attr::get(&c, &generator, if field { "field" } else { "ring" }).unwrap();
            assert!(c.host.same_object(&parent, &owner));
        }
    }
}

#[test]
fn inferred_factory_descriptors_publish_source_parents_and_elements() {
    use crate::ops::slim_po3_factories::{SFIELD, SRING};
    let c = Ctx::new(Context::global(), &NativeHost);
    let source = super::ring(&c, "inferred_source_x");
    let symbol = slot::get_item(
        &c,
        &attr::get(&c, &source, "symbols").unwrap(),
        &Value::int(0),
    )
    .unwrap();
    for (descriptor, field) in [(&SRING, false), (&SFIELD, true)] {
        let output = super::run(&c, descriptor, vec![symbol.clone()]).unwrap();
        let parent = slot::get_item(&c, &output, &Value::int(0)).unwrap();
        let element = slot::get_item(&c, &output, &Value::int(1)).unwrap();
        assert!(instance::of(&parent).is_some());
        assert!(instance::of(&element).is_some());
        let owner = attr::get(&c, &element, if field { "field" } else { "ring" }).unwrap();
        assert!(c.host.same_object(&parent, &owner));
    }
}

#[test]
fn puiseux_factory_descriptors_publish_the_source_family() {
    use crate::ops::slim_po3_factories::{PUISEUX_PARENT, PUISEUX_RING};
    let c = Ctx::new(Context::global(), &NativeHost);
    let args = vec![Value::str("factory_puiseux_x"), Value::Domain(Dom::QQ)];
    let owner = super::run(&c, &PUISEUX_PARENT, args.clone()).unwrap();
    assert!(instance::of(&owner).is_some());
    let output = super::run(&c, &PUISEUX_RING, args).unwrap();
    let owner = slot::get_item(&c, &output, &Value::int(0)).unwrap();
    let generator = slot::get_item(&c, &output, &Value::int(1)).unwrap();
    assert!(instance::of(&owner).is_some());
    assert!(instance::of(&generator).is_some());
    assert!(
        c.host
            .same_object(&owner, &attr::get(&c, &generator, "ring").unwrap())
    );
}
