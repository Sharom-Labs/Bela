//! Intrinsic numeric compatibility selected by immutable owner descriptors.
use crate::payload::{Payload, PayloadDescriptor};
use crate::{Result, Value};
use num_bigint::BigInt;

pub struct LegacyNumeric {
    pub descriptors: &'static [fn() -> &'static PayloadDescriptor],
    pub remainder_absent: fn(&Payload) -> bool,
    pub fraction: fn(&Payload) -> Option<(BigInt, BigInt)>,
    pub equal: fn(&Value, &Value) -> Option<bool>,
    pub compare: fn(&str, &Value, &Value) -> Option<Result<bool>>,
}
fn protocol(payload: &Payload) -> Option<&'static LegacyNumeric> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<usize, &'static LegacyNumeric>> =
        std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for protocol in crate::registry::services::<LegacyNumeric>() {
                for descriptor in protocol.descriptors {
                    assert!(
                        index
                            .insert(descriptor() as *const _ as usize, protocol)
                            .is_none(),
                        "duplicate numeric owner descriptor"
                    );
                }
            }
            index
        })
        .get(&(payload.descriptor() as *const _ as usize))
        .copied()
}
pub fn fraction(payload: &Payload) -> Option<(BigInt, BigInt)> {
    protocol(payload).and_then(|protocol| (protocol.fraction)(payload))
}
pub fn equal(a: &Value, b: &Value) -> Option<bool> {
    let mut previous = None;
    for value in [a, b] {
        if let Value::Payload(payload) = value {
            if let Some(protocol) = protocol(payload) {
                let pointer = protocol as *const _ as usize;
                if previous == Some(pointer) {
                    continue;
                }
                previous = Some(pointer);
                if let Some(result) = (protocol.equal)(a, b) {
                    return Some(result);
                }
            }
        }
    }
    None
}
pub fn compare(op: &str, a: &Value, b: &Value) -> Option<Result<bool>> {
    let mut previous = None;
    for value in [a, b] {
        if let Value::Payload(payload) = value {
            if let Some(protocol) = protocol(payload) {
                let pointer = protocol as *const _ as usize;
                if previous == Some(pointer) {
                    continue;
                }
                previous = Some(pointer);
                if let Some(result) = (protocol.compare)(op, a, b) {
                    return Some(result);
                }
            }
        }
    }
    None
}

pub fn remainder_absent(payload: &Payload) -> bool {
    protocol(payload).is_some_and(|p| (p.remainder_absent)(payload))
}
