use super::{Host, NativeHost};
use crate::Value;

#[test]
fn native_class_call_protocol_honors_constructor_policy() {
    use crate::class_identity::{
        CallerConstructor, Class, Constructor, Identity, Info, Keywords, OwnedMetadata,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    fn metadata() -> Arc<OwnedMetadata> {
        Arc::new(OwnedMetadata {
            info: Info {
                name: "Example".into(),
                module: "native".into(),
                qualname: "Example".into(),
            },
            bases: vec![],
        })
    }
    fn constructor(
        _context: &crate::Ctx<'_>,
        _class: &Class,
        args: &[Value],
        kwargs: &Keywords,
    ) -> crate::Result<Value> {
        Ok(Value::Tuple(vec![
            Value::Tuple(args.to_vec()),
            Value::Dict(
                kwargs
                    .iter()
                    .map(|(k, v)| (Value::str(k), v.clone()))
                    .collect(),
            ),
        ]))
    }
    let native = Value::ClassIdentity(Identity::new(metadata(), Constructor::Native(constructor)));
    assert!(NativeHost.is_callable(&native));
    let result = NativeHost
        .call_kw(
            &native,
            vec![Value::int(3)],
            vec![("flag".into(), Value::Bool(true))],
        )
        .unwrap();
    assert_eq!(result.py_repr().unwrap(), "((3,), {'flag': True})");
    struct Caller(Arc<AtomicUsize>);
    impl CallerConstructor for Caller {
        fn call(
            &self,
            _context: &crate::Ctx<'_>,
            args: &[Value],
            kwargs: &Keywords,
        ) -> crate::Result<Value> {
            self.0.fetch_add(1, Ordering::SeqCst);
            assert!(kwargs.is_empty());
            Ok(args[0].clone())
        }
    }
    let count = Arc::new(AtomicUsize::new(0));
    let caller = Value::ClassIdentity(Identity::new(
        metadata(),
        Constructor::Caller(Arc::new(Caller(count.clone()))),
    ));
    assert!(
        matches!(NativeHost.call(&caller,vec![Value::int(7)]).unwrap(),Value::Int(n) if n.to_i64() == Some(7))
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);
    let unavailable = Value::ClassIdentity(Identity::new(metadata(), Constructor::Unavailable));
    assert!(NativeHost.is_callable(&unavailable));
    for error in [
        NativeHost.call(&unavailable, vec![]).unwrap_err(),
        NativeHost
            .call_kw(&unavailable, vec![], vec![("x".into(), Value::int(1))])
            .unwrap_err(),
    ] {
        assert_eq!(
            crate::error::exception_class(&error),
            Some("NotImplementedError")
        );
        assert_eq!(
            crate::error::error_message(&error),
            "native constructor for Example is not available"
        );
    }
}

#[test]
fn singleton_identity_does_not_coerce_numeric_values() {
    assert!(NativeHost.same_object(&Value::None, &Value::None));
    for flag in [false, true] {
        assert!(NativeHost.same_object(&Value::Bool(flag), &Value::Bool(flag)));
        assert!(!NativeHost.same_object(&Value::Bool(flag), &Value::Bool(!flag)));
        assert!(!NativeHost.same_object(&Value::Bool(flag), &Value::int(i64::from(flag))));
    }
}

#[test]
fn native_rich_equality_and_inequality() {
    let c = bela_core::Context::new();
    for (a, b, equal) in [
        (
            Value::Bool(true),
            Value::Expr(c.special(bela_core::Special::True)),
            true,
        ),
        (
            Value::Bool(false),
            Value::Expr(c.special(bela_core::Special::False)),
            true,
        ),
        (Value::Bool(true), Value::Bool(false), false),
        (Value::Bool(true), Value::int(1), true),
        (Value::None, Value::Bool(false), false),
    ] {
        assert!(
            matches!(NativeHost.rich_compare("==", &a, &b).unwrap(), Value::Bool(x) if x == equal)
        );
        assert!(
            matches!(NativeHost.rich_compare("!=", &a, &b).unwrap(), Value::Bool(x) if x != equal)
        );
    }
}
