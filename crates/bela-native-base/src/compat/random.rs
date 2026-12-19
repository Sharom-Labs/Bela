//! Compatibility signatures over N7-owned state and mechanical primitive slots.
use crate::{NativeError, Result, Value};
use num_bigint::BigInt;
use std::sync::{Arc, Mutex};
use bela_core::Error;

pub type Stream = Arc<Mutex<crate::stream::State>>;
pub trait PrimitiveSource {
    fn draw(&mut self) -> Result<f64>;
    fn bits(&mut self, k: u64) -> Result<BigInt>;
    fn index_bits(&mut self, k: u32) -> Result<usize>;
    fn index_below(&mut self, n: usize) -> Result<usize>;
    // A capability, not a default algorithm: preserves a host's bound
    // _randbelow/getrandbits lookup and custom override boundary.
    fn below(&mut self, n: &BigInt) -> Result<BigInt>;
    fn take_gaussian(&mut self) -> Result<Option<f64>>;
    fn store_gaussian(&mut self, value: Option<f64>) -> Result<()>;
}
pub type Source<'a> = Box<dyn PrimitiveSource + 'a>;

pub use crate::bytes_repr::bytes_repr;
pub fn type_error(message: impl Into<String>) -> NativeError {
    Error::Type(message.into()).into()
}
pub fn new(seed: &Value) -> Result<Stream> {
    match (crate::stream::services().new)(seed)? {
        Value::Random(stream) => Ok(stream),
        _ => Err(Error::Type("stream owner returned an invalid native state".into()).into()),
    }
}
struct SourceBridge(Value);
impl SourceBridge {
    fn payload(&self) -> &crate::payload::Payload {
        let Value::Payload(p) = &self.0 else {
            unreachable!("validated stream source")
        };
        p
    }
    fn slots(&self) -> &'static crate::stream::Protocol {
        self.payload()
            .descriptor()
            .spec()
            .stream
            .expect("validated stream slots")
    }
}
impl PrimitiveSource for SourceBridge {
    fn draw(&mut self) -> Result<f64> {
        (self.slots().draw)(self.payload())
    }
    fn bits(&mut self, k: u64) -> Result<BigInt> {
        (self.slots().bits)(self.payload(), k)
    }
    fn index_bits(&mut self, k: u32) -> Result<usize> {
        (self.slots().index_bits)(self.payload(), k)
    }
    fn index_below(&mut self, n: usize) -> Result<usize> {
        (self.slots().index_below)(self.payload(), n)
    }
    fn below(&mut self, n: &BigInt) -> Result<BigInt> {
        (self.slots().below)(self.payload(), n)
    }
    fn take_gaussian(&mut self) -> Result<Option<f64>> {
        (self.slots().take_gaussian)(self.payload())
    }
    fn store_gaussian(&mut self, v: Option<f64>) -> Result<()> {
        (self.slots().store_gaussian)(self.payload(), v)
    }
}
pub fn source(value: &Value) -> Result<Source<'static>> {
    let value = (crate::stream::services().source)(value)?;
    let Value::Payload(p) = &value else {
        return Err(type_error("invalid stream source transport"));
    };
    if p.descriptor().spec().stream.is_none() {
        return Err(type_error("missing stream primitive slots"));
    }
    Ok(Box::new(SourceBridge(value)))
}
pub fn replace_state(value: &Value, state: &dyn std::any::Any) -> Result<()> {
    (crate::stream::services().replace_state)(value, state)
}

struct IndexSource<'a>(Source<'a>);
impl crate::IndexRng for IndexSource<'_> {
    fn below(&mut self, n: usize) -> Result<usize> {
        if n == 0 {
            return Err(Error::InvalidArgument("empty range for randrange()".into()).into());
        }
        self.0.index_below(n)
    }
}
pub fn index_source(source: Source<'_>) -> Box<dyn crate::IndexRng + '_> {
    Box::new(IndexSource(source))
}

pub struct Defaults {
    pub randint: fn(&dyn crate::Host, &BigInt, &BigInt) -> Result<BigInt>,
    pub stdlib_randbelow: fn(&dyn crate::Host, &BigInt) -> Result<BigInt>,
    pub randrange: fn(&dyn crate::Host, &BigInt) -> Result<BigInt>,
}
pub fn defaults() -> &'static Defaults {
    static OWNER: std::sync::OnceLock<&'static Defaults> = std::sync::OnceLock::new();
    OWNER.get_or_init(|| {
        crate::registry::service("runtime.random-defaults/v1").expect("random owner installed")
    })
}
