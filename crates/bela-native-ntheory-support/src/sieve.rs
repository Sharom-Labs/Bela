//! The payload of the N1 owned payload: a SymPy `Sieve` object (its tables,
//! `bela_ntheory::generate::Sieve`, and its `sieve_interval` as given),
//! and the process-wide `sieve` both adapters share.
//!
//! SymPy's `sieve` is one global object whose growth other functions
//! observe (`primerange` takes the held primes first; `prime(n)` extends
//! it). Both adapters hand out [`global`]: Python's
//! `sympy.ntheory.generate.sieve`, C's `bela_val_sieve_global`.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use bela_core::Error;
use bela_ntheory::generate::{Sieve, SieveError};

use bela_native_base::{NativeError, Result, Value};

/// A `Sieve` object: shared and mutable, as SymPy's.
pub struct SieveValue {
    state: Tables,
    /// `sieve_interval` as given (an `int` is also the tables' block size;
    /// any other object stays only here).
    interval: Mutex<Value>,
}

impl SieveValue {
    /// `Sieve(sieve_interval)` with `sieve_interval` an `int` (checked
    /// positive by the caller).
    pub fn new(interval: u64) -> SieveValue {
        SieveValue {
            state: Tables::Own(Mutex::new(Sieve::new(interval))),
            interval: Mutex::new(Value::int(interval as i64)),
        }
    }

    /// A sieve with the given tables (unpickling).
    pub fn from_state(s: Sieve, interval: Value) -> SieveValue {
        SieveValue {
            state: Tables::Own(Mutex::new(s)),
            interval: Mutex::new(interval),
        }
    }

    /// The tables, locked.
    pub fn lock(&self) -> MutexGuard<'_, Sieve> {
        match &self.state {
            Tables::Own(m) => m.lock().unwrap_or_else(|e| e.into_inner()),
            Tables::Global => bela_ntheory::generate::global::global(),
        }
    }

    /// `sieve_interval`.
    pub fn interval(&self) -> Value {
        self.interval
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// `self.sieve_interval = v`: an `int` (or `bool`) is also the block
    /// size; another object leaves the tables' block size at 0, which the
    /// sieve's growth reports as SymPy's `[True] * block_size` error.
    pub fn set_interval(&self, v: Value) {
        let size = match &v {
            Value::Int(i) => {
                use num_traits::ToPrimitive;
                let b = i.to_big();
                if b.sign() == num_bigint::Sign::Minus {
                    0
                } else {
                    b.to_u64().unwrap_or(u64::MAX)
                }
            }
            Value::Bool(b) => u64::from(*b),
            _ => 0,
        };
        self.lock().interval = size;
        *self.interval.lock().unwrap_or_else(|e| e.into_inner()) = v;
    }

    /// `repr(self)`.
    pub fn repr(&self) -> Result<String> {
        self.lock().repr().map_err(sieve_error)
    }
}

/// The tables of a [`SieveValue`]: its own, or the engine's global ones
/// (`bela_ntheory::generate::global`, which the engine's functions grow).
enum Tables {
    Own(Mutex<Sieve>),
    Global,
}

/// SymPy's module-level `sieve`: the engine's global tables.
pub fn global() -> &'static Arc<SieveValue> {
    static G: OnceLock<Arc<SieveValue>> = OnceLock::new();
    G.get_or_init(|| {
        Arc::new(SieveValue {
            state: Tables::Global,
            interval: Mutex::new(Value::int(1_000_000)),
        })
    })
}

/// A sieve method's error as SymPy's exception.
pub fn sieve_error(e: SieveError) -> NativeError {
    NativeError::Core(match e {
        SieveError::Index(m) => Error::Index(m),
        SieveError::Overflow(m) => Error::Overflow(m),
    })
}

// prep-N7: preserve the existing Arc, native formatting, truth and C tag.
use bela_native_base::payload::{
    CopyMemo, CopyMode, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueProtocols,
};
fn data(p: &Payload) -> &SieveValue {
    SIEVE.borrow(p).expect("sieve payload token")
}
fn render(p: &Payload, _: Render) -> Result<String> {
    data(p).repr()
}
fn copy(
    p: &Payload,
    _: &bela_native_base::Ctx<'_>,
    _: CopyMode,
    _: &mut CopyMemo,
) -> Result<Value> {
    Ok(Value::Payload(p.clone()))
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "Sieve",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 18,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Err(Error::SympifyType("Sieve").into()),
    truth: Some(|_, _| Ok(true)),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy,
};
pub static SIEVE: PayloadType<SieveValue> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: None,
    key: "ntheory.Sieve",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_type_name: |_| None,
    legacy_render: render,
    debug: |_, f| f.write_str("<Sieve>"),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |_, _| Ok(()),
    // A retained non-integer sieve_interval may contain a runtime source.
    runtime_free: |p| {
        data(p)
            .interval
            .try_lock()
            .is_ok_and(|v| crate::runtime_free(&v))
    },
    // The previous Sieve leaf did not traverse/clear its interval during GC.
    trace_unique: |_, _| true,
    clear_unique: None,
});
pub fn value(data: Arc<SieveValue>) -> Value {
    SIEVE.value(data)
}
pub fn share(value: &Value) -> Option<Arc<SieveValue>> {
    SIEVE.retain(value)
}
