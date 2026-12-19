//! Owner-supplied context readers. The caller's context is never reconstructed.
//!
//! In particular, its call-scoped projection leases must outlive the reader.
use crate::{Ctx, Result, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const POLYS_RING: &str = "polys.context.ring";
pub const POLYS_DOMAIN: &str = "polys.context.domain_snapshot";

pub struct Reader {
    pub key: &'static str,
    pub read: fn(&Ctx<'_>, &Value) -> Result<Value>,
}

fn readers() -> &'static HashMap<&'static str, &'static Reader> {
    static READERS: OnceLock<HashMap<&'static str, &'static Reader>> = OnceLock::new();
    READERS.get_or_init(|| {
        let mut index = HashMap::new();
        for reader in crate::registry::extensions()
            .iter()
            .flat_map(|e| e.context_readers)
        {
            assert!(
                index.insert(reader.key, *reader).is_none(),
                "duplicate context reader {}",
                reader.key
            );
        }
        index
    })
}

pub fn read(key: &str, context: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(reader) = readers().get(key) {
        return (reader.read)(context, value);
    }
    Err(bela_core::Error::Unsupported(format!("context reader {key} is not installed")).into())
}
