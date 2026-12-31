//! Adapter-owned payload codecs. Selection is immutable descriptor/capability
//! metadata, not Python-class probing and not a mathematical dispatcher.
use bela_native::payload::{Attempt, CapabilitySpec, Exposure, PayloadDescriptor};
use bela_native::{NativeError, Value};
use pyo3::prelude::*;
use std::collections::HashMap;
use std::sync::OnceLock;

mod compound_domain;
mod fast;
pub(crate) mod files;
mod manual;
pub(crate) mod matrices;
mod po4;
// prep-N7
mod sieve;
// prep-N6
mod discrete;
// prep-N13: native tower ownership, selected without a class probe.
mod integrals;
// prep-N4
mod arrays;
pub(super) mod bound_variable;
pub(super) mod head;
pub(super) mod held_math;
pub(super) mod native_set;
mod numeric;
mod numeric_scalars;
mod numeric_solution;
mod numeric_value;
pub(super) mod pattern_match;
pub(super) mod rule;

pub(super) fn validate_fast(index: usize) -> PyResult<()> {
    if matches!(
        bela_native::OPS[index].fast,
        Some(bela_native::Fast::Owner(_))
    ) {
        fast::prepared(index)?;
    }
    Ok(())
}
/// Installation-only plan selection. The callable stores the resulting
/// typed function pointer, never an Any token or a hot registry lookup.
pub(super) fn free_module_plan(
    index: usize,
) -> PyResult<Option<bela_native_polys::ops::polys::agca::FreeModuleFn>> {
    if !matches!(
        bela_native::OPS[index].fast,
        Some(bela_native::Fast::Owner(_))
    ) {
        return Ok(None);
    }
    let Some(fast::Prepared::FreeModule(plan)) = fast::prepared(index)? else {
        return Ok(None);
    };
    let op = bela_native::OPS[index];
    if op.params.len() != 2
        || !bela_native::required_positional_arity(op, 2)
        || op.params.iter().any(|p| p.ty != bela_native::Ty::Any)
        || op.cacheit
        || op.detached
        || op.identity_on_basic
        || op.classmethod
        || op.staticmethod
        || op.runtime_class.is_some()
        || op.foreign_receiver.is_some()
        || op.instance_field.is_some()
        || !op.source_defaults.is_empty()
    {
        return Err(pyo3::exceptions::PyRuntimeError::new_err(
            "invalid domain-and-index descriptor shape",
        ));
    }
    Ok(Some(plan.compute))
}

pub(super) struct PyCodec {
    pub descriptor: &'static PayloadDescriptor,
    pub encode: for<'py> fn(&super::PyHost<'py>, &bela_core::Context, Value) -> PyResult<Py<PyAny>>,
}
pub(super) struct PyCapability {
    pub capability: &'static CapabilitySpec,
    pub decode: for<'py> fn(
        &super::PyHost<'py>,
        &bela_core::Context,
        &Bound<'py, PyAny>,
        &[Value],
    ) -> Result<Attempt<Value>, NativeError>,
}
fn codecs() -> &'static HashMap<usize, &'static PyCodec> {
    static INDEX: OnceLock<HashMap<usize, &'static PyCodec>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = HashMap::new();
        for codec in [
            &matrices::CODEC,
            &po4::PRIME,
            &manual::CODEC,
            &compound_domain::CODEC,
            &arrays::CODEC,
            &numeric::CODEC,
            &super::series_expansion::CODEC,
            &super::operator_value::CODEC,
            &numeric_solution::CODEC,
            &head::CODEC,
            &bound_variable::CODEC,
            &numeric_value::CODEC,
            &held_math::CODEC,
            &super::asymptotic_relation::CODEC,
            &native_set::CODEC,
            &pattern_match::CODEC,
            &rule::CODEC,
            &super::polynomial::CODEC,
            &super::groebner_basis::CODEC,
            &integrals::TOWER,
            &sieve::CODEC,
            // prep-N6
            &discrete::GROUP,
            &discrete::WORD,
            &discrete::OBJECT,
        ] {
            assert!(
                index
                    .insert(codec.descriptor as *const _ as usize, codec)
                    .is_none(),
                "duplicate Python payload codec"
            );
        }
        index
    })
}
pub(super) fn capability(spec: &'static CapabilitySpec) -> Option<&'static PyCapability> {
    static INDEX: OnceLock<HashMap<usize, &'static PyCapability>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for codec in [
                &arrays::CAPABILITY,
                &manual::SNAPSHOT,
                &po4::POLY_SNAPSHOT,
                &po4::TYPE_LABEL,
                &po4::MODULE,
                &po4::MATMUL_BUILTINS,
                &po4::MATRIX_FIELD,
                &po4::DENSE_STORAGE,
                &po4::DENSE_INPUT,
                &po4::SPARSE_INPUT,
                &po4::DENSE_VIEW,
                &po4::DOMAIN_VIEW,
                &po4::VIEW_CLASS,
                &po4::BOOL,
                &po4::BASIC,
                &po4::SIGNED,
                &po4::UNSIGNED,
                &po4::UNSIGNED_VECTOR,
                &po4::SHAPE,
                &po4::INTEGER,
                &po4::PAIR,
                &po4::PAIRS,
                &po4::PUBLISH,
                &po4::OF_TYPE,
                &po4::PRIME_VIEW,
                &po4::OBJECTS,
            ] {
                assert!(
                    index
                        .insert(codec.capability as *const _ as usize, codec)
                        .is_none(),
                    "duplicate Python capability codec"
                );
            }
            index
        })
        .get(&(spec as *const _ as usize))
        .copied()
}
pub(super) fn encode<'py>(
    py: Python<'py>,
    value: Value,
    receiver: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let Value::Payload(payload) = &value else {
        unreachable!("payload codec")
    };
    let descriptor = payload.descriptor();
    if descriptor.spec().exposure == Exposure::SnapshotOnly {
        return Err(pyo3::exceptions::PyRuntimeError::new_err(format!(
            "internal snapshot-only payload {} escaped",
            descriptor.spec().key
        )));
    }
    let codec = codecs()
        .get(&(descriptor as *const _ as usize))
        .ok_or_else(|| {
            pyo3::exceptions::PyRuntimeError::new_err(format!(
                "missing Python payload codec {}",
                descriptor.spec().key
            ))
        })?;
    let host = super::PyHost::with_receiver(py, receiver);
    (codec.encode)(&host, crate::ctx(), value).map(|object| object.into_bound(py))
}

// prep-N13: preserve the former fixed adapter exception constructor, including
// empty args and behavior when a source module's binding was reassigned.
pub(super) fn legacy_exception(module: &str, class: &str, args: &[Value]) -> Option<PyErr> {
    integrals::legacy_exception(module, class, args)
}

// prep-N5: adapter record transport is selected by the owner's field codec key.
mod physics;
pub(super) struct RecordCodec {
    pub key: &'static str,
    pub store: for<'py> fn(
        Python<'py>,
        &bela_native::record::State,
        String,
        &Bound<'py, PyAny>,
    ) -> PyResult<()>,
    pub retains_origin: fn(&str) -> bool,
}
pub(super) fn record_codec(key: &str) -> PyResult<&'static RecordCodec> {
    static INDEX: OnceLock<HashMap<&'static str, &'static RecordCodec>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for codec in [&physics::UNITS, &physics::CONTROL] {
                assert!(
                    index.insert(codec.key, codec).is_none(),
                    "duplicate record codec"
                );
            }
            index
        })
        .get(key)
        .copied()
        .ok_or_else(|| {
            pyo3::exceptions::PyRuntimeError::new_err(format!("missing record field codec {key}"))
        })
}
