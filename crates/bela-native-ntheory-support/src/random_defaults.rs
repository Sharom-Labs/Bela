//! Owner defaults over the actual host, not copied into the runtime.
use num_bigint::BigInt;
use bela_core::Error;
use bela_native_base::{Host, NativeError, Result, Value};
/// Empty unit-step randint(a, b) diagnostic from the followed stdlib.
pub fn empty_randint(minor: u8, a: &BigInt, b: &BigInt) -> String {
    if minor >= 14 {
        format!("empty range in randint({a}, {b})")
    } else if minor == 11 {
        format!(
            "empty range for randrange() ({a}, {}, {})",
            b + 1,
            b - a + 1
        )
    } else {
        format!("empty range in randrange({a}, {})", b + 1)
    }
}
pub fn randint(host: &dyn Host, a: &BigInt, b: &BigInt) -> Result<BigInt> {
    if let Some(value) = host.random_override(
        &Value::Builtin("_sympy_random"),
        "randint",
        vec![Value::Int(a.clone().into()), Value::Int(b.clone().into())],
    )? {
        return Ok(host.index_integer(&value)?.to_big());
    }
    if a > b {
        return Err(Error::InvalidArgument(empty_randint(host.cpython_minor(), a, b)).into());
    }
    Ok(a + host
        .random_source(&Value::Builtin("_sympy_random"))?
        .below(&(b - a + 1))?)
}
pub fn stdlib_randbelow(host: &dyn Host, n: &BigInt) -> Result<BigInt> {
    if *n <= BigInt::from(0) {
        return Err(NativeError::Core(Error::InvalidArgument(
            "empty range for randrange()".into(),
        )));
    }
    host.random_source(&Value::Builtin("_stdlib_random"))?
        .below(n)
}
pub fn randrange(host: &dyn Host, n: &BigInt) -> Result<BigInt> {
    if let Some(value) = host.random_override(
        &Value::Builtin("_sympy_random"),
        "randrange",
        vec![Value::Int(n.clone().into())],
    )? {
        return Ok(host.index_integer(&value)?.to_big());
    }
    if *n <= BigInt::from(0) {
        return Err(Error::InvalidArgument("empty range for randrange()".into()).into());
    }
    host.random_source(&Value::Builtin("_sympy_random"))?
        .below(n)
}

pub static DEFAULTS: bela_native_base::random::Defaults = bela_native_base::random::Defaults {
    randint,
    stdlib_randbelow,
    randrange,
};
pub static SERVICE: bela_native_base::registry::Service = bela_native_base::registry::Service {
    key: "runtime.random-defaults/v1",
    value: &DEFAULTS,
};
