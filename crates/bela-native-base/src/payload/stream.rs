//! Mechanical owner stream slots. No seeding/distribution algorithms or engine types.
use crate::payload::Payload;
use crate::{Result, Value};
use num_bigint::BigInt;
use std::any::Any;
pub struct Protocol {
    pub draw: fn(&Payload) -> Result<f64>,
    pub bits: fn(&Payload, u64) -> Result<BigInt>,
    pub index_bits: fn(&Payload, u32) -> Result<usize>,
    pub below: fn(&Payload, &BigInt) -> Result<BigInt>,
    pub index_below: fn(&Payload, usize) -> Result<usize>,
    pub take_gaussian: fn(&Payload) -> Result<Option<f64>>,
    pub store_gaussian: fn(&Payload, Option<f64>) -> Result<()>,
}
pub struct Services {
    pub new: fn(&Value) -> Result<Value>,
    pub source: fn(&Value) -> Result<Value>,
    // Borrowed transport only: the owner validates its own engine state type.
    pub replace_state: fn(&Value, &dyn Any) -> Result<()>,
}
pub fn services() -> &'static Services {
    static OWNER: std::sync::OnceLock<&'static Services> = std::sync::OnceLock::new();
    OWNER.get_or_init(|| {
        let mut owners = crate::registry::extensions()
            .iter()
            .filter_map(|e| e.stream_services);
        let owner = owners.next().expect("registered native stream owner");
        assert!(owners.next().is_none(), "duplicate native stream owners");
        owner
    })
}

/// Owner-held mutable state. Cloning takes the owner's original deep snapshot;
/// cloning a stream handle still shares the outer Arc, as before.
pub struct State {
    payload: Payload,
    snapshot: fn(&Payload) -> Payload,
}
impl State {
    pub fn new(payload: Payload, snapshot: fn(&Payload) -> Payload) -> Self {
        Self { payload, snapshot }
    }
    pub fn payload(&self) -> &Payload {
        &self.payload
    }
}
impl Clone for State {
    fn clone(&self) -> Self {
        Self {
            payload: (self.snapshot)(&self.payload),
            snapshot: self.snapshot,
        }
    }
}
