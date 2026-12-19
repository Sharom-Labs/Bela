//! Host registration is process-global, so verify it in an isolated test binary.
use std::sync::atomic::{AtomicUsize, Ordering};
use bela_api::objects::{Value, method};
use bela_core::display::digits::builtin_limit;
use bela_core::display::digits::install_host_limit;
use bela_core::display::digits::set_builtin_limit;
use bela_core::{Context, Error};

static LIMIT: AtomicUsize = AtomicUsize::new(640);
fn host_limit() -> usize {
    LIMIT.load(Ordering::Relaxed)
}

#[test]
fn live_host_setting_owns_native_integer_representation_limit() {
    install_host_limit(host_limit);
    assert_eq!(builtin_limit(), 640);
    assert!(matches!(
        set_builtin_limit(4300),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        set_builtin_limit(639),
        Err(Error::InvalidArgument(_))
    ));
    let c = Context::new();
    let n = Value::integer(num_bigint::BigInt::from(10).pow(640));
    assert!(matches!(
        method(&c, &n, "__repr__", &[], &[]),
        Err(Error::InvalidArgument(_))
    ));
    LIMIT.store(0, Ordering::Relaxed);
    assert_eq!(builtin_limit(), 0);
    assert!(
        matches!(method(&c, &n, "__str__", &[], &[]).unwrap(), Value::Str(s) if s.len() == 641)
    );
    LIMIT.store(641, Ordering::Relaxed);
    assert_eq!(builtin_limit(), 641);
    assert!(
        matches!(method(&c, &n, "__repr__", &[], &[]).unwrap(), Value::Str(s) if s.len() == 641)
    );
}
