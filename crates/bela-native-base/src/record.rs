//! Named mutable fields for engine-owned runtime objects.
use crate::{Result, Value, shared::Shared};
use bela_core::Error;
#[derive(Debug, Default)]
pub struct Record {
    pub fields: Vec<(String, Value)>,
    /// Runtime provenance for field identity; portable fields remain engine-owned.
    pub origins: Vec<(String, Value)>,
    pub revision: u64,
}
pub type State = Shared<Record>;

/// Owner-selected field preparation, completed before taking the write lock.
pub struct PreparedField {
    pub value: Value,
    pub origin: Option<Value>,
}
/// Neutral schema for registered owner records. Legacy kinds migrate to this
/// contract together with their adapter field codecs, without changing storage.
pub struct RecordSchema {
    pub key: &'static str,
    pub class: &'static crate::object::class::ClassSpec,
    // prep-N5: attached once, retaining schema selection on the existing owner.
    pub protocols: &'static crate::protocols::Protocols,
    pub legacy_kind: Option<&'static Kind>,
    pub base: Option<&'static RecordSchema>,
    pub view: View,
    pub field_codec: &'static str,
    pub declares: &'static [&'static str],
    pub delegate: Option<&'static Delegate>,
    pub prepare: fn(&crate::Ctx<'_>, &str, Value, Option<Value>) -> Result<PreparedField>,
    pub copy: fn(
        &crate::Ctx<'_>,
        &State,
        crate::payload::CopyMode,
        &mut crate::payload::CopyMemo,
    ) -> Result<State>,
}

pub mod kinds;
pub use kinds::KINDS;

/// How the Python adapter encodes a value written to a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// Portable data (Beam).
    Plain,
    /// Adapter field transport selected by its owner's schema key.
    Owner(&'static str),
    /// A Cartan child kept shared (RootSystem, WeylGroup).
    Children,
    /// Scalars portable, everything else the runtime's own value.
    Cartan,
}

/// How the record's Python view is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The record itself (`_SharedRecord`).
    Record,
    /// A Basic instance of the registered class on the `_node` field.
    Node,
    /// `object.__new__(cls)` of the Python class.
    Object,
    /// `cls._from_shared_state(record)`.
    FromState,
}

/// Attributes other than `own` are read from the field `to`.
pub struct Delegate {
    pub own: &'static [&'static str],
    pub to: &'static str,
}

/// One record kind: its class, native base, field codec and view.
pub struct Kind {
    pub class: crate::object::class::ClassSpec,
    pub base: Option<&'static Kind>,
    pub codec: Codec,
    pub view: View,
    /// Method names the class itself defines (natively resolved on it, as
    /// Python's MRO does, for every subclass).
    pub declares: &'static [&'static str],
    pub delegate: Option<Delegate>,
}

impl Kind {
    /// The Python module of the view (`sympy.x` -> `sympy_bela.x`).
    pub fn python_module(&self) -> String {
        format!(
            "sympy_bela{}",
            self.class.module.strip_prefix("sympy").unwrap_or("")
        )
    }

    /// The kind itself, then its native bases.
    pub fn mro(&'static self) -> impl Iterator<Item = &'static Kind> {
        std::iter::successors(Some(self), |k| k.base)
    }
}

/// The declared kind of a record kind name.
pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS
        .iter()
        .copied()
        .find(|k| k.class.name == name)
        .or_else(|| schema(name).and_then(|schema| schema.legacy_kind))
}

fn codec(kind: &str) -> Option<Codec> {
    self::kind(kind).map(|k| k.codec)
}

/// The class along a record kind's native MRO that declares `method`
/// (`Standard_Cartan` for a Cartan type's `rank`); `None` when no class
/// declares it, so the table entry is the kind's own.
pub fn method_owner(kind: &str, method: &str) -> Option<&'static str> {
    self::kind(kind)?
        .mro()
        .find(|k| k.declares.contains(&method))
        .map(|k| k.class.name)
}

/// The record behind a value.
pub fn state_of(value: &Value) -> Result<State> {
    match value {
        Value::Shared(object) => object.typed::<Record>(),
        _ => None,
    }
    .ok_or_else(|| Error::Type("expected a shared record".into()).into())
}

/// Bulk default-layout proof requested by an engine algorithm. Every field
/// must be a direct native descriptor; every method must be the named table
/// entry. Adapters may decline rather than speculate about user descriptors.
pub struct Profile<'a> {
    pub fields: &'a [&'a str],
    pub integer_fields: &'a [&'a str],
    pub methods: &'a [(&'a str, &'a str)],
}

pub fn new(kind: &str, fields: Vec<(String, Value)>) -> Result<State> {
    let kind = self::kind(kind)
        .ok_or_else(|| Error::Type(format!("unknown shared record kind {kind}")))?
        .class
        .name;
    let schema = schema(kind);
    let mut origins = Vec::new();
    let fields = fields
        .into_iter()
        .map(|(name, value)| {
            validate_field(kind, &value)?;
            let value = if let Some(schema) = schema {
                let prepared =
                    (schema.prepare)(&crate::protocols::native_ctx(), &name, value, None)?;
                if let Some(origin) = prepared.origin {
                    origins.push((name.clone(), origin));
                }
                prepared.value
            } else {
                crate::owned_data::own(value)?
            };
            Ok((name, value))
        })
        .collect::<Result<_>>()?;
    let record = Record {
        fields,
        origins,
        revision: 0,
    };
    Ok(if let Some(schema) = schema {
        Shared::with_protocols(kind, schema.protocols, record)
    } else {
        Shared::new(kind, record)
    })
}

/// prep-N5: immutable schema selection by the already declared record class.
/// A created state retains it in its attached protocol table, so writes do not
/// search the registry and preparation still precedes the transactional lock.
pub fn schema(name: &str) -> Option<&'static RecordSchema> {
    static INDEX: std::sync::OnceLock<
        std::collections::HashMap<&'static str, &'static RecordSchema>,
    > = std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for schema in crate::registry::extensions()
                .iter()
                .flat_map(|e| e.record_schemas)
            {
                assert!(
                    index.insert(schema.class.name, *schema).is_none(),
                    "duplicate record class schema"
                );
            }
            index
        })
        .get(name)
        .copied()
}

pub fn get(state: &State, name: &str) -> Result<Value> {
    state
        .lock()
        .map_err(|_| Error::Type("shared record state poisoned".into()))?
        .fields
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| Error::Type(format!("missing shared field {name}")).into())
}
pub fn set(state: &State, name: String, value: Value) -> Result<()> {
    set_runtime(state, name, value, None)
}
/// Write the portable field and its optional runtime identity in one transaction.
pub fn set_runtime(state: &State, name: String, value: Value, origin: Option<Value>) -> Result<()> {
    validate_field(state.object().kind(), &value)?;
    let (value, origin) =
        if let Some(schema) = state.object().protocols().and_then(|p| p.record_schema) {
            let field = (schema.prepare)(&crate::protocols::native_ctx(), &name, value, origin)?;
            (field.value, field.origin)
        } else {
            (crate::owned_data::own(value)?, origin)
        };
    let (previous, old_origin) = {
        let mut guard = state
            .lock()
            .map_err(|_| Error::Type("shared record state poisoned".into()))?;
        guard.revision = guard.revision.wrapping_add(1);
        let old_origin = guard
            .origins
            .iter()
            .position(|(n, _)| n == &name)
            .map(|i| guard.origins.remove(i));
        if let Some(origin) = origin {
            guard.origins.push((name.clone(), origin));
        }
        let previous = if let Some((_, v)) = guard.fields.iter_mut().find(|(n, _)| n == &name) {
            Some(std::mem::replace(v, value))
        } else {
            guard.fields.push((name, value));
            None
        };
        (previous, old_origin)
    };
    // Releasing a runtime-owned value can run a finalizer. Never do so
    // while holding the field lock: the finalizer may use this record.
    drop((previous, old_origin));
    Ok(())
}
pub fn runtime_get(state: &State, name: &str) -> Result<Value> {
    let guard = state
        .lock()
        .map_err(|_| Error::Type("shared record state poisoned".into()))?;
    guard
        .origins
        .iter()
        .chain(guard.fields.iter())
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| Error::Type(format!("missing shared field {name}")).into())
}
pub fn is_cartan(kind: &str) -> bool {
    codec(kind) == Some(Codec::Cartan)
}

/// Box an unmaterialized C scalar once without racing a native field writer.
pub fn runtime_field(state: &State, name: &str) -> Result<(Value, u64, bool)> {
    let guard = state
        .lock()
        .map_err(|_| Error::Type("shared record state poisoned".into()))?;
    if let Some((_, value)) = guard.origins.iter().find(|(n, _)| n == name) {
        return Ok((value.clone(), guard.revision, true));
    }
    let value = guard
        .fields
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| Error::Type(format!("missing shared field {name}")))?;
    Ok((value, guard.revision, false))
}
pub fn cache_origin(state: &State, name: &str, revision: u64, origin: Value) -> Result<()> {
    let mut guard = state
        .lock()
        .map_err(|_| Error::Type("shared record state poisoned".into()))?;
    if guard.revision == revision && !guard.origins.iter().any(|(n, _)| n == name) {
        guard.origins.push((name.into(), origin));
        return Ok(());
    }
    drop(guard);
    drop(origin);
    Ok(())
}

/// A kind whose instances are Basic expressions on their `_node` field.
pub fn has_node(kind: &str) -> bool {
    self::kind(kind).is_some_and(|k| k.view == View::Node)
}

fn validate_field(kind: &str, value: &Value) -> Result<()> {
    if is_cartan(kind)
        && matches!(
            value,
            Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Set(_) | Value::FrozenSet(_)
        )
    {
        return Err(Error::Type(
            "Cartan container fields require a live runtime-owned value, not a container snapshot"
                .into(),
        )
        .into());
    }
    Ok(())
}

pub fn copy(state: &State, deep: bool) -> Result<State> {
    if let Some(schema) = state.object().protocols().and_then(|p| p.record_schema) {
        let mode = if deep {
            crate::payload::CopyMode::Deep
        } else {
            crate::payload::CopyMode::Shallow
        };
        return (schema.copy)(
            &crate::protocols::native_ctx(),
            state,
            mode,
            &mut crate::payload::CopyMemo::default(),
        );
    }
    copy_fields(state, deep)
}

/// Existing graph/origin copy mechanics; schema owners select this policy.
pub fn copy_fields(state: &State, deep: bool) -> Result<State> {
    let (fields, origins) = {
        let guard = state
            .lock()
            .map_err(|_| Error::Type("shared record state poisoned".into()))?;
        (
            guard.fields.clone(),
            if deep { vec![] } else { guard.origins.clone() },
        )
    };
    let mut memo = std::collections::HashMap::new();
    let fields = fields
        .into_iter()
        .map(|(key, value)| {
            Ok((
                key,
                if deep {
                    crate::owned_data::deep_copy(value, &mut memo)?
                } else {
                    value
                },
            ))
        })
        .collect::<Result<_>>()?;
    let result = new(state.object().kind(), fields)?;
    result
        .lock()
        .map_err(|_| Error::Type("shared record state poisoned".into()))?
        .origins = origins;
    Ok(result)
}
