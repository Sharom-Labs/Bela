//! Stateful CPython streams and the Host boundary for primitive draws.
use num_bigint::BigInt;
use std::sync::{Arc, Mutex, OnceLock};
use bela_core::Error;
use bela_native_base::{NativeError, Result, Value};
use bela_ntheory::rng::{PyRandom, RandomSource};
pub fn type_error(message: impl Into<String>) -> NativeError {
    Error::Type(message.into()).into()
}

pub type Stream = bela_native_base::random::Stream;
type EngineStream = Arc<Mutex<PyRandom>>;
pub type Source<'a> = Box<dyn RandomSource<Error = NativeError> + 'a>;

pub fn new(seed: &Value) -> Result<Stream> {
    let rng = match seed {
        Value::None => PyRandom::from_entropy().map_err(Error::InvalidArgument)?,
        Value::Int(i) => PyRandom::new(&i.to_big()),
        Value::Bool(b) => PyRandom::from_u64(u64::from(*b)),
        Value::Float(f) => {
            PyRandom::from_u64(bela_native_base::context::hashing::float(*f) as u64)
        }
        Value::Str(s) => PyRandom::from_bytes(s.as_bytes()),
        Value::Bytes(b) => PyRandom::from_bytes(b),
        _ => {
            return Err(type_error(
                "The only supported seed types are:\nNone, int, float, str, bytes, and bytearray.",
            ));
        }
    };
    Ok(handle(rng))
}

enum Target {
    Owned(EngineStream),
    Sympy(EngineStream),
}
struct EngineSource(Target);
impl EngineSource {
    fn mutex(&self) -> &Mutex<PyRandom> {
        match &self.0 {
            Target::Owned(s) => s,
            Target::Sympy(s) => s,
        }
    }
}
impl RandomSource for EngineSource {
    type Error = NativeError;
    fn draw(&mut self) -> Result<f64> {
        Ok(self
            .mutex()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .random())
    }
    fn bits(&mut self, k: u64) -> Result<BigInt> {
        self.mutex()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .try_getrandbits(k)
            .map_err(|_| NativeError::Memory)
    }
    fn index_bits(&mut self, k: u32) -> Result<usize> {
        Ok(RandomSource::index_bits(
            &mut *self.mutex().lock().unwrap_or_else(|e| e.into_inner()),
            k,
        )
        .unwrap())
    }
    fn index_below(&mut self, n: usize) -> Result<usize> {
        bela_ntheory::rng::source_below_index(self, n)
    }
    fn take_gaussian(&mut self) -> Result<Option<f64>> {
        Ok(RandomSource::take_gaussian(
            &mut *self.mutex().lock().unwrap_or_else(|e| e.into_inner()),
        )
        .unwrap())
    }
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<()> {
        RandomSource::store_gaussian(
            &mut *self.mutex().lock().unwrap_or_else(|e| e.into_inner()),
            value,
        )
        .unwrap();
        Ok(())
    }
}

fn engine_source(value: &Value) -> Result<EngineSource> {
    let target = match value {
        Value::Random(r) => {
            let state = r.lock().unwrap_or_else(|e| e.into_inner());
            Target::Owned(
                STREAM
                    .retain(&Value::Payload(state.payload().clone()))
                    .expect("owner random state"),
            )
        }
        Value::Builtin("_sympy_random") => Target::Sympy(native_rng().clone()),
        Value::Builtin("_stdlib_random") => {
            static RNG: OnceLock<std::result::Result<EngineStream, String>> = OnceLock::new();
            Target::Owned(
                RNG.get_or_init(|| PyRandom::from_entropy().map(|r| Arc::new(Mutex::new(r))))
                    .as_ref()
                    .map_err(|e| Error::InvalidArgument(e.clone()))?
                    .clone(),
            )
        }
        _ => {
            return Err(type_error(format!(
                "expected a random stream, got {}",
                value.builtin_type_name().unwrap_or("object")
            )));
        }
    };
    Ok(EngineSource(target))
}

pub fn source(value: &Value) -> Result<Source<'static>> {
    Ok(Box::new(engine_source(value)?))
}
/// The identical concrete source in its neutral capability box (one allocation).
pub fn primitive_source(value: &Value) -> Result<bela_native_base::random::Source<'static>> {
    Ok(crate::primitive_source::primitive(engine_source(value)?))
}

pub fn replace_state(value: &Value, input: &dyn std::any::Any) -> Result<()> {
    let state = state(input)?;
    let target = engine_source(value)?;
    *target.mutex().lock().unwrap_or_else(|e| e.into_inner()) = state.clone();
    Ok(())
}

pub use bela_native_base::bytes_repr::bytes_repr;

/// The native host's random generator (seeded once per process).
pub fn native_rng() -> &'static Arc<Mutex<PyRandom>> {
    static RNG: std::sync::OnceLock<Arc<Mutex<PyRandom>>> = std::sync::OnceLock::new();
    RNG.get_or_init(|| {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        Arc::new(Mutex::new(PyRandom::from_u64(seed)))
    })
}

use bela_native_base::payload::{
    CopyMemo, CopyMode, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueProtocols,
};
fn data(p: &Payload) -> &Mutex<PyRandom> {
    STREAM.borrow(p).expect("stream token")
}
fn source_value(value: &Value) -> Result<Value> {
    let stream = match engine_source(value)?.0 {
        Target::Owned(stream) | Target::Sympy(stream) => stream,
    };
    Ok(STREAM.value(stream))
}
fn copy(
    p: &Payload,
    _: &bela_native_base::Ctx<'_>,
    _: CopyMode,
    _: &mut CopyMemo,
) -> Result<Value> {
    Ok(Value::Payload(p.clone()))
}
static PRIMITIVES: bela_native_base::stream::Protocol = bela_native_base::stream::Protocol {
    draw: |p| Ok(data(p).lock().unwrap_or_else(|e| e.into_inner()).random()),
    bits: |p, k| {
        data(p)
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .try_getrandbits(k)
            .map_err(|_| NativeError::Memory)
    },
    index_bits: |p, k| {
        Ok(
            RandomSource::index_bits(&mut *data(p).lock().unwrap_or_else(|e| e.into_inner()), k)
                .unwrap(),
        )
    },
    index_below: |p, n| {
        struct Native<'a>(&'a Payload);
        impl RandomSource for Native<'_> {
            type Error = NativeError;
            fn draw(&mut self) -> Result<f64> {
                (PRIMITIVES.draw)(self.0)
            }
            fn bits(&mut self, k: u64) -> Result<BigInt> {
                (PRIMITIVES.bits)(self.0, k)
            }
            fn index_bits(&mut self, k: u32) -> Result<usize> {
                (PRIMITIVES.index_bits)(self.0, k)
            }
            fn take_gaussian(&mut self) -> Result<Option<f64>> {
                (PRIMITIVES.take_gaussian)(self.0)
            }
            fn store_gaussian(&mut self, v: Option<f64>) -> Result<()> {
                (PRIMITIVES.store_gaussian)(self.0, v)
            }
        }
        bela_ntheory::rng::source_below_index(&mut Native(p), n)
    },
    below: |p, n| {
        struct Native<'a>(&'a Payload);
        impl RandomSource for Native<'_> {
            type Error = NativeError;
            fn draw(&mut self) -> Result<f64> {
                (PRIMITIVES.draw)(self.0)
            }
            fn bits(&mut self, k: u64) -> Result<BigInt> {
                (PRIMITIVES.bits)(self.0, k)
            }
            fn take_gaussian(&mut self) -> Result<Option<f64>> {
                (PRIMITIVES.take_gaussian)(self.0)
            }
            fn store_gaussian(&mut self, value: Option<f64>) -> Result<()> {
                (PRIMITIVES.store_gaussian)(self.0, value)
            }
        }
        RandomSource::below(&mut Native(p), n)
    },
    take_gaussian: |p| {
        Ok(
            RandomSource::take_gaussian(&mut *data(p).lock().unwrap_or_else(|e| e.into_inner()))
                .unwrap(),
        )
    },
    store_gaussian: |p, v| {
        RandomSource::store_gaussian(&mut *data(p).lock().unwrap_or_else(|e| e.into_inner()), v)
            .unwrap();
        Ok(())
    },
};
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "RandomStream",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 180,
    render: |_, _, _| Ok("<random stream>".into()),
    to_expr: |_, _| Err(Error::SympifyType("sympy_bela._sympy_bela.RandomStream").into()),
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
pub static STREAM: PayloadType<Mutex<PyRandom>> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: Some(&PRIMITIVES),
    legacy_type_name: |_| Some("RandomStream"),
    key: "ntheory.RandomSource",
    exposure: Exposure::SnapshotOnly,
    protocols: &PROTOCOLS,
    legacy_render: |_, _: Render| Ok("<random stream>".into()),
    debug: |_, f| f.write_str("<random stream>"),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
});
pub static SERVICES: bela_native_base::stream::Services = bela_native_base::stream::Services {
    new: |seed| new(seed).map(Value::Random),
    source: source_value,
    replace_state,
};

fn snapshot(p: &Payload) -> Payload {
    let rng = data(p).lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Value::Payload(p) = STREAM.value(Arc::new(Mutex::new(rng))) else {
        unreachable!("owner stream payload")
    };
    p
}
fn handle(rng: PyRandom) -> Stream {
    let Value::Payload(p) = STREAM.value(Arc::new(Mutex::new(rng))) else {
        unreachable!("owner stream payload")
    };
    Arc::new(Mutex::new(bela_native_base::stream::State::new(
        p, snapshot,
    )))
}
/// Decode old direct engine callers and neutral snapshots from other prep lanes.
pub fn state(input: &dyn std::any::Any) -> Result<PyRandom> {
    if let Some(rng) = input.downcast_ref::<PyRandom>() {
        return Ok(rng.clone());
    }
    if let Some(state) = input.downcast_ref::<bela_native_base::stream::State>() {
        let rng = STREAM
            .borrow(state.payload())
            .ok_or_else(|| type_error("invalid random state transport"))?;
        return Ok(rng.lock().unwrap_or_else(|e| e.into_inner()).clone());
    }
    Err(type_error("invalid random state transport"))
}
