//! Owner-declared closed record protocols for native assembly. These are
//! compiler/binding proofs, not mathematical projections or instance caches.
use super::class::ClassSpec;
use crate::Op;
pub struct Protocol {
    pub class: &'static ClassSpec,
    pub ordinary_fields: &'static [&'static str],
    pub none_members: &'static [&'static str],
    pub forbidden_members: &'static [&'static str],
    pub instance_required: &'static [&'static str],
    pub instance_excludes: &'static [&'static str],
    pub methods: &'static [(&'static str, &'static Op)],
    pub getters: &'static [(&'static str, &'static Op)],
    pub builtin_members: &'static [(&'static str, &'static str)],
    /// Expected first super __init__, if initialization is elided.
    pub super_init: Option<&'static str>,
}

/// Plain dict-subclass records with a common field prefix and one literal
/// integer-tuple key apiece, or an empty dict when the key is None. All tuple
/// data and record policy come from owners.
pub struct DictBatch<'a> {
    pub protocol: &'static Protocol,
    pub fields: &'a [(&'a str, crate::Value)],
    pub keys: &'a [Option<Vec<i64>>],
    pub item: &'a crate::Value,
    /// Plain post-insertion fields, one value per record in each column.
    /// Owners prove these writes commute with surrounding closed operations.
    pub suffixes: &'a [(&'a str, &'a [crate::Value])],
    /// For a singleton batch, return its declared native bound method instead
    /// of a tuple of records. Binding stays inside the closed materialization.
    pub method: Option<&'static str>,
}
