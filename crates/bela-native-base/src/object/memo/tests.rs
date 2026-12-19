use super::*;
use crate::{Host, NativeHost};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
fn hits_refresh_recency_and_failures_are_not_cached() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let cache = Cache::new(2);
    for key in [1, 2] {
        cache
            .call(&c, Value::int(key), || Ok(Value::int(key)))
            .unwrap();
    }
    cache
        .call(&c, Value::int(1), || panic!("cache hit recomputed"))
        .unwrap();
    cache.call(&c, Value::int(3), || Ok(Value::int(3))).unwrap();
    cache
        .call(&c, Value::int(2), || {
            Err(bela_core::Error::Runtime("miss".into()).into())
        })
        .unwrap_err();
    assert_eq!(
        cache.info(),
        Info {
            hits: 1,
            misses: 4,
            maxsize: Some(2),
            currsize: 2
        }
    );
    cache.clear();
    assert_eq!(
        cache.info(),
        Info {
            hits: 0,
            misses: 0,
            maxsize: Some(2),
            currsize: 0
        }
    );
}

#[test]
fn settings_preserve_installed_configuration_policy() {
    assert_eq!(
        Settings::parse("YES", "1000").unwrap(),
        Settings {
            enabled: true,
            maxsize: Some(1000)
        }
    );
    assert_eq!(
        Settings::parse("debug", "None").unwrap(),
        Settings {
            enabled: true,
            maxsize: None
        }
    );
    assert_eq!(
        Settings::parse("no", "0").unwrap(),
        Settings {
            enabled: false,
            maxsize: Some(0)
        }
    );
    assert_eq!(
        Settings::parse("invalid", "bad").unwrap_err(),
        "SYMPY_CACHE_SIZE must be a valid integer or None. Got: bad"
    );
    assert_eq!(
        Settings::parse("invalid", "1").unwrap_err(),
        "unrecognized value for SYMPY_USE_CACHE: invalid"
    );
}

#[test]
fn unbounded_cache_does_not_evict() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let cache = Cache::with_maxsize(None);
    for key in 0..20 {
        cache.call(&c, Value::int(key), || Ok(Value::None)).unwrap();
    }
    cache
        .call(&c, Value::int(0), || panic!("unbounded entry was evicted"))
        .unwrap();
    assert_eq!(cache.info().maxsize, None);
    assert_eq!(cache.info().currsize, 20);
}

#[test]
fn typed_keys_retain_call_presentation() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let integer = typed_key(&c, &[Value::int(1)], &[]).unwrap();
    let boolean = typed_key(&c, &[Value::Bool(true)], &[]).unwrap();
    assert!(!crate::native_eq(&integer, &boolean));
    let positional = typed_key(&c, &[Value::int(1)], &[]).unwrap();
    let keyword = typed_key(&c, &[], &[("x".into(), Value::int(1))]).unwrap();
    assert!(!crate::native_eq(&positional, &keyword));
    let ordered = typed_key(
        &c,
        &[],
        &[("x".into(), Value::int(1)), ("y".into(), Value::int(2))],
    )
    .unwrap();
    let reversed = typed_key(
        &c,
        &[],
        &[("y".into(), Value::int(2)), ("x".into(), Value::int(1))],
    )
    .unwrap();
    assert!(!crate::native_eq(&ordered, &reversed));
}

#[test]
fn unhashable_body_error_retries_without_caching_the_retry() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let cache = Cache::new(2);
    let mut calls = 0;
    let result = cache
        .call_unhashable_fallback(&c, Value::int(1), || {
            calls += 1;
            if calls == 1 {
                Err(bela_core::Error::Type("unhashable type: 'operand'".into()).into())
            } else {
                Ok(Value::None)
            }
        })
        .unwrap();
    assert!(matches!(result, Value::None));
    assert_eq!(calls, 2);
    assert_eq!(cache.info().currsize, 0);
    cache
        .call_unhashable_fallback(&c, Value::int(2), || {
            calls += 1;
            Err(bela_core::Error::Type("different".into()).into())
        })
        .unwrap_err();
    assert_eq!(calls, 3);
}

struct Reentrant {
    cache: Arc<Cache>,
    hashes: AtomicUsize,
    comparisons: AtomicUsize,
}
impl Host for Reentrant {
    fn hash_value(&self, _: &Value) -> Result<i64> {
        self.hashes.fetch_add(1, Ordering::SeqCst);
        // Taking the cache lock here must be safe.
        self.cache.info();
        Ok(17)
    }
    fn rich_compare(&self, _: &str, a: &Value, b: &Value) -> Result<Value> {
        self.comparisons.fetch_add(1, Ordering::SeqCst);
        self.cache.clear();
        Ok(Value::Bool(crate::native_eq(a, b)))
    }
}

#[test]
fn equality_clear_invalidates_the_candidate_and_hash_is_not_replayed() {
    let cache = Arc::new(Cache::new(2));
    let host = Reentrant {
        cache: cache.clone(),
        hashes: AtomicUsize::new(0),
        comparisons: AtomicUsize::new(0),
    };
    let c = Ctx::new(bela_core::Context::global(), &host);
    cache
        .call(&c, Value::int(1), || Ok(Value::str("first")))
        .unwrap();
    let value = cache
        .call(&c, Value::int(1), || Ok(Value::str("second")))
        .unwrap();
    assert!(crate::native_eq(&value, &Value::str("second")));
    assert_eq!(host.hashes.load(Ordering::SeqCst), 2);
    assert_eq!(host.comparisons.load(Ordering::SeqCst), 1);
    assert_eq!(cache.info().currsize, 1);
}

#[test]
fn zero_capacity_does_not_hash() {
    let cache = Arc::new(Cache::new(0));
    let host = Reentrant {
        cache: cache.clone(),
        hashes: AtomicUsize::new(0),
        comparisons: AtomicUsize::new(0),
    };
    let c = Ctx::new(bela_core::Context::global(), &host);
    cache.call(&c, Value::None, || Ok(Value::None)).unwrap();
    assert_eq!(host.hashes.load(Ordering::SeqCst), 0);
    assert_eq!(cache.info().misses, 1);
    assert_eq!(cache.info().currsize, 0);
}

struct OnDrop {
    cache: std::sync::Weak<Cache>,
    drops: Arc<AtomicUsize>,
}
impl Drop for OnDrop {
    fn drop(&mut self) {
        if let Some(cache) = self.cache.upgrade() {
            cache.info();
        }
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn eviction_and_clear_release_values_after_unlocking() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let cache = Arc::new(Cache::new(1));
    let drops = Arc::new(AtomicUsize::new(0));
    for key in [1, 2] {
        cache
            .call(&c, Value::int(key), || {
                Ok(Value::Foreign(Arc::new(OnDrop {
                    cache: Arc::downgrade(&cache),
                    drops: drops.clone(),
                })))
            })
            .unwrap();
    }
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    cache.clear();
    assert_eq!(drops.load(Ordering::SeqCst), 2);
}

#[test]
fn post_computation_presence_check_does_not_refresh_recency() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let cache = Cache::new(2);
    cache
        .call(&c, Value::int(1), || {
            cache.call(&c, Value::int(1), || Ok(Value::None))?;
            cache.call(&c, Value::int(2), || Ok(Value::None))?;
            Ok(Value::None)
        })
        .unwrap();
    cache.call(&c, Value::int(3), || Ok(Value::None)).unwrap();
    cache
        .call(&c, Value::int(2), || {
            panic!("presence check refreshed key 1")
        })
        .unwrap();
}

#[test]
fn recursive_same_key_insertion_keeps_inner_cached_value() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let cache = Cache::new(2);
    let result = cache
        .call(&c, Value::int(1), || {
            cache.call(&c, Value::int(1), || Ok(Value::str("inner")))?;
            Ok(Value::str("outer"))
        })
        .unwrap();
    assert!(crate::native_eq(&result, &Value::str("outer")));
    let retained = cache
        .call(&c, Value::int(1), || panic!("lost inner value"))
        .unwrap();
    assert!(crate::native_eq(&retained, &Value::str("inner")));
}
