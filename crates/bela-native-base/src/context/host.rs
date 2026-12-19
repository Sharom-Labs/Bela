//! Adapter runtime contract and its native-only implementation.
//!
//! Conceptual service groups expand into one Host trait in declaration order.
//! Their defaults define native semantics; adapters override runtime services.
//!
//! The host supplies the services where SymPy's semantics depend on its Python
//! runtime: sympifying arbitrary objects, truth and type inspection, callbacks,
//! and duck-typed method dispatch. Kernels reach these services through [`Ctx`];
//! [`NativeHost`] uses the native defaults without a Python runtime.

use super::conversion::{float_int, int_literal, int_type_error};
use super::{Ctx, SympifyOptions};
use super::{
    native_compare, native_convert, native_eq, native_float, native_items, native_sympify,
    native_truthy,
};
use crate::error::{NativeError, Result};
use crate::op::Op;
use crate::value::Value;
use num_bigint::BigInt;
use std::sync::Arc;
use bela_core::{Context, Error, Expr, Integer, Node, Number, Special};

/// PRIVATE_FUNCTIONS: recover a native mathematical class from retained
/// owner metadata or its canonical opaque node class, never a printed name.
pub fn native_node_class(value: &Value) -> Option<&'static crate::object::class::ClassSpec> {
    if let Some(state) = crate::object::instance::of(value) {
        return crate::object::instance::spec(&state).ok();
    }
    if let crate::payload::Attempt::Handled(Value::Str(name)) =
        value_service(&crate::NativeHost, value, "native_node_class", &[]).ok()?
    {
        return crate::object::class::all().find(|spec| spec.name == name.as_ref());
    }
    let Value::Expr(node) = value else {
        return None;
    };
    let Node::Opaque(class, _) = node.node() else {
        return None;
    };
    if let Some(spec) =
        crate::object::class::all().find(|spec| crate::object::class::node_class(spec) == *class)
    {
        return Some(spec);
    }
    // Python may publish a different opaque class for its actual default
    // type. That must not erase the callable/data descriptors of the native
    // engine's canonical class. Do not route arbitrary registered subclasses
    // through a base: their own metadata and overrides remain authoritative.
    crate::registry::extensions()
        .iter()
        .flat_map(|bundle| bundle.node_class_aliases)
        .find(|alias| (alias.canonical)() == *class)
        .map(|alias| alias.class)
}

/// PRIVATE_FUNCTIONS: recover a genuine native view for a projected Basic.
/// Reuse an existing live owner; otherwise invoke the registered Rust
/// constructor with recursively retained parents. Mutable constructor fields
/// remain real instance attributes, not synthetic properties or records.
fn native_node_owner(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let Value::Expr(node) = value else {
        return Ok(None);
    };
    let Some(spec) = native_node_class(value) else {
        return Ok(None);
    };
    if let Some(owner) = crate::object::instance::live_for_node(spec, node) {
        return Ok(Some(owner));
    }
    if !matches!(
        crate::object::class::layout(spec),
        crate::object::class::Layout::BasicBacked
    ) || crate::object::class::find_method(spec, "__new__").is_none()
    {
        return Ok(None);
    }
    let mut arguments = Vec::new();
    for node in node.args() {
        let argument = Value::Expr(node.clone());
        arguments.push(native_node_owner(c, &argument)?.unwrap_or(argument));
    }
    crate::class_identity::Identity::construct(&spec.identity(), c, &arguments, &[]).map(Some)
}

/// A runtime random-index source, acquired once per operation. Kernels own
/// the shuffle/choice mathematics; the source only supplies primitive draws.
pub trait IndexRng {
    fn below(&mut self, n: usize) -> Result<usize>;
}

/// How a callable's parameters are named ([`Host::callable_parameters`]).
pub enum ParamSpec {
    /// `f.nargs` holds this one count.
    Nargs(usize),
    /// The names of `inspect.signature(f).parameters`.
    Names(Vec<String>),
}

/// SymPy's `NotImplementedError` (`filldedent`ed) for `imageset` of a
/// callable taking several argument counts.
pub const IMAGESET_NARGS_MESSAGE: &str = "\nThis function can take more than 1 arg but the \
potentially complicated\nset input has not been analyzed at this point to know its \
dimensions.\nTODO";

pub mod services;

/// The services of the adapter's runtime (see the module docs).
pub trait Host: HostView {
    /// Optional dialect wording for a zero divisor in a rational ground field.
    fn rational_ground_zero_division(&self) -> Option<&'static str> {
        None
    }

    /// Whether the SymPy dialect presents FLINT ground types: SymPy 1.14
    /// selects them when python-flint is usable (`SYMPY_GROUND_TYPES`).
    /// The dialect then uses the dense `DFM` matrix format; the arithmetic
    /// stays the engine's either way.
    fn flint_ground_types(&self) -> bool {
        false
    }

    /// The number of positional parameters a host callable takes, when the
    /// runtime can tell (`Function.from_formula` binds one symbol each).
    fn parameter_count(&self, _f: &Value) -> Result<Option<usize>> {
        Ok(None)
    }

    /// Capture a scalar callback on bound indices. Runtimes without a
    /// trace protocol (or a callback requiring actual integers) return None;
    /// the operation owns the bounded concrete fallback.
    fn trace_index_formula(&self, _f: &Value, _indices: &[Expr]) -> Result<Option<Value>> {
        Ok(None)
    }

    /// Owner-selected mechanical snapshot/ownership transport. Native values
    /// have already passed their owner's typed reader; runtimes override this
    /// to decode live objects using their installed capability codec.
    /// Owner-defined internal services retain the original host and typed data
    /// in explicitly selected descriptors. None requests the owner's old default.
    fn owner_service(
        &self,
        _spec: &'static crate::payload::CapabilitySpec,
        _arguments: &[Value],
    ) -> Option<Result<Value>> {
        None
    }

    fn capability(
        &self,
        core: &Context,
        source: &Value,
        request: crate::payload::CapabilityRequest<'_>,
    ) -> Result<crate::payload::Attempt<Value>> {
        (request.spec.native)(&Ctx::new(core, &NativeHost), source, request.arguments)
    }
    /// Synchronous caller-owned output for an explicitly selected capability.
    /// The owner validates its output schema; runtime never inspects the type.
    /// Declining retains the ordinary owned-value capability path.
    fn capability_into(
        &self,
        _core: &Context,
        _source: &Value,
        _request: crate::payload::CapabilityRequest<'_>,
        _output: &mut dyn std::any::Any,
    ) -> Result<crate::payload::Attempt<()>> {
        Ok(crate::payload::Attempt::Declined)
    }
    services::containers::methods_0!();
    services::physics::methods_0!();
    services::runtime::methods_0!();
    services::physics::methods_1!();
    services::containers::methods_1!();
    services::runtime::methods_1!();
    services::containers::methods_2!();
    services::randomness::methods_0!();
    services::physics::methods_2!();
    services::errors::methods_0!();
    services::expressions::methods_0!();
    services::numbers::methods_0!();
    services::objects::methods_0!();
    services::polynomials::methods_0!();
    services::runtime::methods_2!();
    services::polynomials::methods_1!();
    services::numbers::methods_1!();
    services::iteration::methods_0!();
    services::containers::methods_3!();
    services::numbers::methods_2!();
    services::objects::methods_1!();
    services::errors::methods_1!();
    services::containers::methods_4!();
    services::objects::methods_2!();
    services::comparison::methods_0!();
    services::containers::methods_5!();
    services::errors::methods_2!();
    services::polynomials::methods_2!();
    services::printing::methods_0!();
    services::numbers::methods_3!();
    services::expressions::methods_1!();
    services::free_groups::methods_0!();
    services::containers::methods_6!();
    services::comparison::methods_1!();
    services::free_groups::methods_1!();
    services::iteration::methods_1!();
    services::containers::methods_7!();
    services::numbers::methods_4!();
    services::calls::methods_0!();
    services::free_groups::methods_2!();
    services::conversion::methods_0!();
    services::runtime::methods_3!();
    services::conversion::methods_1!();
    services::comparison::methods_2!();
    services::expressions::methods_2!();
    services::calls::methods_1!();
    services::runtime::methods_4!();
    services::printing::methods_1!();
    services::calls::methods_2!();
    services::arithmetic::methods_0!();
    services::objects::methods_3!();
    services::containers::methods_8!();
    services::printing::methods_2!();
    services::objects::methods_4!();
    services::containers::methods_9!();
    services::objects::methods_5!();
    services::containers::methods_10!();
    services::calls::methods_3!();
    services::printing::methods_3!();
    services::numbers::methods_5!();
    services::conversion::methods_2!();
    services::calls::methods_4!();
    services::expressions::methods_3!();
    services::arithmetic::methods_1!();
    services::expressions::methods_4!();
    services::containers::methods_11!();
    services::arrays::methods_1!();
    services::calls::methods_5!();
    services::expressions::methods_5!();
    services::physics::methods_3!();
    services::objects::methods_6!();
    services::polynomials::methods_3!();
    services::matrices::methods_2!();
    services::matrices::methods_n16!();
    services::polynomials::methods_4!();
    services::numbers::methods_6!();
    services::arithmetic::methods_2!();
    services::numbers::methods_7!();
    services::arithmetic::methods_3!();
    services::errors::methods_3!();
    services::objects::methods_7!();
    services::expressions::methods_6!();
    services::physics::methods_4!();
    services::calls::methods_6!();
    services::arrays::methods_2!();
    services::expressions::methods_7!();
    services::errors::methods_4!();
    services::containers::methods_12!();
    services::expressions::methods_8!();
    services::objects::methods_8!();
    services::conversion::methods_3!();
    services::comparison::methods_3!();
    services::expressions::methods_9!();
    services::iteration::methods_2!();
    services::expressions::methods_10!();
    services::printing::methods_4!();
    services::errors::methods_5!();
    services::printing::methods_5!();
    services::expressions::methods_11!();
    services::objects::methods_9!();
    services::containers::methods_13!();
    services::iteration::methods_3!();
    services::runtime::methods_5!();
    services::polynomials::methods_5!();
    services::comparison::methods_4!();
    services::randomness::methods_1!();
    services::containers::methods_14!();
    services::containers::methods_slim_pr1!();
}

/// A collection's items, by kind (see [`Host::items`]).
#[derive(Clone, Debug)]
pub enum Items {
    /// A mapping's `(key, value)` items, in its order.
    Mapping(Vec<(Value, Value)>),
    /// A set's items, in its iteration order.
    Set(Vec<Value>),
    /// Any other iterable's items.
    Sequence(Vec<Value>),
}

/// The host of a caller without a Python runtime: every value is native.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeHost;

impl Host for NativeHost {}

#[cfg(test)]
#[path = "host/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "host/function_context_tests.rs"]
mod function_context_tests;

/// Object-safe borrowed forwarding preserves the actual Host and its overrides.
pub trait HostView {
    fn as_host(&self) -> &dyn Host;
}
impl<T: Host> HostView for T {
    fn as_host(&self) -> &dyn Host {
        self
    }
}
/// Compatibility for defaults that originally had only a Host, not a Ctx.
/// No global or replacement context is manufactured for these callbacks.
pub struct LegacyHost {
    pub descriptors: &'static [fn() -> &'static crate::payload::PayloadDescriptor],
    pub other: fn(&Value, &dyn Host, &str, &[Value]) -> Result<crate::payload::Attempt<Value>>,
    pub call: fn(
        &crate::payload::Payload,
        &dyn Host,
        &str,
        &[Value],
    ) -> Result<crate::payload::Attempt<Value>>,
}
pub fn value_service(
    host: &dyn Host,
    value: &Value,
    key: &str,
    arguments: &[Value],
) -> Result<crate::payload::Attempt<Value>> {
    let Value::Payload(payload) = value else {
        if matches!(value, Value::Shared(_) | Value::RuntimeObject(_)) {
            static OWNERS: std::sync::OnceLock<Vec<&'static LegacyHost>> =
                std::sync::OnceLock::new();
            for owner in OWNERS.get_or_init(|| crate::registry::services::<LegacyHost>().collect())
            {
                if let crate::payload::Attempt::Handled(value) =
                    (owner.other)(value, host, key, arguments)?
                {
                    return Ok(crate::payload::Attempt::Handled(value));
                }
            }
        }
        return Ok(crate::payload::Attempt::Declined);
    };
    static INDEX: std::sync::OnceLock<std::collections::HashMap<usize, &'static LegacyHost>> =
        std::sync::OnceLock::new();
    let owner = INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for policy in crate::registry::services::<LegacyHost>() {
                for descriptor in policy.descriptors {
                    assert!(
                        index
                            .insert(descriptor() as *const _ as usize, policy)
                            .is_none(),
                        "duplicate legacy Host descriptor"
                    );
                }
            }
            index
        })
        .get(&(payload.descriptor() as *const _ as usize))
        .copied();
    match owner {
        Some(owner) => (owner.call)(payload, host, key, arguments),
        None => Ok(crate::payload::Attempt::Declined),
    }
}
