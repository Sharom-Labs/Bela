//! Linked by the facade test binary, where the real owner registry is installed.
use bela_native_base::Value;
use bela_native_ntheory_support::random;
use bela_ntheory::rng::PyRandom;

#[test]
fn primitive_bridge_retains_the_same_stream_and_gaussian_cache() {
    let stream = random::new(&Value::int(42)).unwrap();
    let value = Value::Random(stream.clone());
    let mut direct = random::source(&value).unwrap();
    let mut bridge = bela_native_base::random::source(&value).unwrap();
    let mut reference = PyRandom::from_u64(42);
    drop(value);
    drop(stream);
    assert_eq!(direct.draw().unwrap(), reference.random());
    assert_eq!(bridge.draw().unwrap(), reference.random());
    assert_eq!(
        direct.bits(100).unwrap(),
        reference.try_getrandbits(100).unwrap()
    );
    assert_eq!(
        bridge.bits(100).unwrap(),
        reference.try_getrandbits(100).unwrap()
    );
    bridge.store_gaussian(Some(1.25)).unwrap();
    assert_eq!(direct.take_gaussian().unwrap(), Some(1.25));
    assert_eq!(bridge.take_gaussian().unwrap(), None);
}

#[test]
fn neutral_state_clone_is_an_independent_engine_snapshot() {
    let stream = random::new(&Value::int(42)).unwrap();
    let value = Value::Random(stream.clone());
    let snapshot = stream.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut source = random::source(&value).unwrap();
    let first = source.draw().unwrap();
    source.draw().unwrap();
    bela_native_base::random::replace_state(&value, &snapshot).unwrap();
    assert_eq!(source.draw().unwrap(), first);
    source.draw().unwrap();
    random::replace_state(&value, &snapshot).unwrap();
    assert_eq!(source.draw().unwrap(), first);
}
