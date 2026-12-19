use crate::object::{class::ClassSpec, instance};
use crate::ops::polys::sparse_element_general14::CLASS;
use crate::ops::slim_po3_publish::source_instance;
use crate::{Ctx, Host, NativeHost, Result, Value};
use bela_core::Context;

#[test]
fn custom_host_representation_probe_keeps_its_adoption_contract() {
    struct MetadataOnly;
    impl Host for MetadataOnly {
        fn native_instance_spec(&self, _: &Value) -> Result<Option<&'static ClassSpec>> {
            Ok(Some(&CLASS))
        }
    }
    let host = MetadataOnly;
    let c = Ctx::new(Context::global(), &host);
    let opaque = Value::int(71);
    assert!(host.native_instance_spec(&opaque).unwrap().is_some());
    assert!(host.general_instance(&opaque).unwrap().is_none());
    assert!(!host.has_general_instance(&opaque).unwrap());
    assert!(!source_instance(&c, &opaque).unwrap());
}

#[test]
fn native_representation_probe_matches_actual_general_handles() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let source = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    for value in [source, Value::int(71), Value::Tuple(vec![])] {
        let expected = NativeHost.general_instance(&value).unwrap().is_some();
        assert_eq!(NativeHost.has_general_instance(&value).unwrap(), expected);
        assert_eq!(source_instance(&c, &value).unwrap(), expected);
    }
}
