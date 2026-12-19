//! Raw host-call metadata for cacheit's typed argument/keyword keys.
//! Mathematical operands remain native expressions; hosts own their raw
//! values so identity-sensitive keys (e.g. float NaN) cannot be recycled.
use std::any::Any;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub trait AssocSignatureKey: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn hash_value(&self) -> u64;
    fn equals(&self, other: &dyn AssocSignatureKey) -> crate::Result<bool>;
}

#[derive(Clone, Default)]
pub enum AssocSignature {
    #[default]
    Default,
    Host(Arc<dyn AssocSignatureKey>),
    /// Foreign hooks/unhashable arguments must dispatch afresh.
    Uncached,
}

impl PartialEq for AssocSignature {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Default, Self::Default) | (Self::Uncached, Self::Uncached) => true,
            (Self::Host(a), Self::Host(b)) => a.equals(b.as_ref()).unwrap_or_else(|error| {
                super::defer_error(error);
                false
            }),
            _ => false,
        }
    }
}
impl Eq for AssocSignature {}
impl Hash for AssocSignature {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Default => 0u8.hash(state),
            Self::Host(key) => {
                1u8.hash(state);
                key.hash_value().hash(state);
            }
            Self::Uncached => 2u8.hash(state),
        }
    }
}
