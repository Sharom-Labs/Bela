//! Shared native runtime: values, binding, identity, protocols and host transport.
//!
//! Operation descriptors and mathematical bodies live in owner native crates.
//! The facade supplies the single composed registry to both adapters. This
//! crate depends only on the kernel and carries no operation implementations.
//!
//! [`Value`], [`Op`], [`bind`], [`Ctx`], [`Host`] and [`NativeError`] are the
//! common value/binding/error contracts, not adapter-specific argument policy.

#[path = "arithmetic/arith.rs"]
pub mod arith;
pub mod attrs;
pub mod bind;
pub mod class_identity;
pub mod container_protocol;
pub mod context;
pub mod context_bridge;
pub mod convention;
pub mod derivative_at_point;
pub mod error;
pub mod function_domain;
pub mod function_value;
pub mod independent_calls;
pub mod indexed;
pub mod iter_host;
pub mod method_dispatch;
pub mod op;
pub mod ops;
pub mod par;
#[path = "compat/random.rs"]
pub mod random;
pub mod raw_ops;
mod raw_value;
pub mod runtime_module;
pub mod runtime_object;
pub mod slice;
pub mod unknown;
pub mod value;

pub use arith::Arith;
pub use bind::{
    Args, MAX_PARAMS, bind, bind_named, bind_with, positional_defaults, required_positional_arity,
    single_argument_slot,
};
pub use context::{
    Ctx, Host, IMAGESET_NARGS_MESSAGE, IndexRng, Items, NativeHost, ParamSpec, Params,
    SympifyOptions, call_predicate, native_eq,
};
pub use error::{NativeError, Result, core_exception, error_message, exception_class};
pub use iter_host::{iter_ctx, with_iter_host};
pub use op::{
    CoeffAddKind, DenseFast, Fast, Kind, Lit, Op, Param, SetFast, Ty, expression_default,
};
pub use ops::{TABLE as OPS, find, methods_of};
pub use value::{NativeIter, Value};

pub mod function_classes;

pub mod shared;
pub mod shared_map;

pub mod object;
pub mod owner;
pub mod payload;
pub mod payloads;
pub mod protocols;
pub mod record;
pub mod registry;

// prep-N11: neutral readers and existing-table compatibility, no owner dependency.
#[path = "context/assumptions_input.rs"]
pub mod assumptions_context;
#[path = "registry/registered_op.rs"]
pub mod registered_op;

// prep-N7: neutral integer input only; domain arithmetic stays above the runtime.
#[path = "context/integer_input.rs"]
pub mod integer_input;

// prep-N7: mechanical primitive data only; state algorithms are owner supplied.
#[path = "context/bytes_repr.rs"]
pub mod bytes_repr;
#[path = "payload/stream.rs"]
pub mod stream;
// prep-N6: primitive hash compatibility; N16 owns its polynomial cases.
pub mod value_hash;
// prep-N8: compatibility data formatter, owned by the existing polynomial payload.
pub mod printing_service;
// prep-N9: generic sorting and descriptor-reference mechanics.
pub mod iter_support;
pub mod operation_ref;
// prep-N12/N15: cold descriptor readers; no owner algorithm in runtime.
// prep-N12: neutral callback signatures preserve existing constructor readers.
#[path = "context/derivative_policy.rs"]
pub mod derivative_policy;
// Generic owned-container mechanics; concrete schemas remain with their owners.
pub mod owned_data;

// Common protocol arithmetic; no area operation implementation.
pub mod arithmetic;

// prep-N14: neutral callbacks and sequence transport.
pub mod call_hooks;
pub mod owned_scope;
pub mod owned_transport;
pub mod runtime_services;
pub mod value_readers;

// Neutral registered kernel transport; operation bodies live in their owner.
pub mod kernel;
