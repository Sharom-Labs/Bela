//! Physics record compatibility paths; storage and transactions remain neutral.
pub use bela_native_base::record::*;
pub mod kinds;
pub mod schemas;
pub use kinds::KINDS;
pub fn is_units(kind: &str) -> bool {
    self::kind(kind).is_some_and(|k| k.codec == Codec::Owner("physics.units"))
}
pub fn is_control(kind: &str) -> bool {
    self::kind(kind).is_some_and(|k| k.codec == Codec::Owner("physics.control"))
}
