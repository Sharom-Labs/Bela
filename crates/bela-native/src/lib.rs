//! The shared native API of bela (design: `docs/design/shared-native-api.md`).
//!
//! One operation table: each SymPy operation's name, typed parameters,
//! defaults, result and error behaviour are declared once here, as an
//! [`Op`] descriptor, and run against the engine crates' kernels. The
//! Python adapter (`crates/bela-py/src/native`) iterates the table and only
//! translates values: PyObject to [`Value`] and back. It holds no argument
//! parsing, defaults or error choices of its own.
//!
//! - [`Value`]: the values operations take and return.
//! - [`Op`] / [`Param`]: the descriptors, declared in [`ops`].
//! - [`bind`]: Python's call binding (positional, keyword, defaults,
//!   variadics) with CPython's `TypeError` messages, shared by both adapters.
//! - [`Ctx`] / [`Host`]: the evaluation context and the host services an
//!   adapter provides (SymPy's `sympify`, truth tests, callbacks, the
//!   duck-typed method dispatch SymPy's Python performs). [`NativeHost`] is
//!   the host of foreign callers without a Python runtime.
//! - [`NativeError`] / [`exception_class`]: one error type, mapped to
//!   SymPy's exception classes by both adapters.

// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(
    all(test, target_os = "macos", debug_assertions),
    allow(linker_messages)
)]

pub use bela_native_base::random as runtime_random;
pub use bela_native_base::*;
/// Typed explicit-matrix owner/accessors; no operation dependency for consumers.
pub use bela_native_matrix_support as matrix_owner;
pub use bela_native_matrix_support::{MatrixClass, MatrixHost, MatrixItems};
pub use bela_native_simplify::report_transport;

mod hooks;
pub mod legacy;
pub mod ops;
pub use hooks::parser_call;

pub use ops::{TABLE as OPS, find, methods_of};

// Unit tests of the base and operation crates that need the whole table run
// here, at their original module paths (see `src/unit_tests`).
#[cfg(test)]
#[path = "../../bela-native-tensor-support/src/arrays/facade_tests/mod.rs"]
pub mod arrays;
#[cfg(test)]
#[path = "unit_tests/bind.rs"]
mod bind_tests;
#[cfg(test)]
#[path = "unit_tests/n17.rs"]
mod n17;
#[cfg(test)]
#[path = "unit_tests/n17b.rs"]
mod n17b;
#[cfg(test)]
#[path = "unit_tests/n1n2.rs"]
mod n1n2;
#[cfg(test)]
#[path = "unit_tests/object/mod.rs"]
pub mod object;
#[cfg(test)]
#[path = "unit_tests/payloads/mod.rs"]
pub mod payloads;
#[cfg(test)]
#[path = "unit_tests/report_transport.rs"]
mod report_transport_tests;
#[cfg(test)]
#[path = "unit_tests/tests.rs"]
mod tests;

// prep-N7: the owner is outside the runtime base.
pub use bela_native_ntheory_support::sieve;

// prep-N7: direct typed owner access for consumers already at the facade.
pub use bela_native_ntheory_support::random;

// prep-N7: owner-local tests link the complete facade registry, without sentinels.
#[cfg(test)]
#[path = "../../bela-native-ntheory-support/src/random_tests.rs"]
mod prep_n7_state_tests;

// prep-N7: same real registry for Sieve ownership tests.
#[cfg(test)]
#[path = "../../bela-native-ntheory-support/src/sieve_tests.rs"]
mod prep_n7_sieve_tests;
// prep-N10: cross-owner test links the full facade operation table.
#[cfg(test)]
#[path = "../../bela-native-diffgeom/tests/ops/diffgeom21_model/native_parent.rs"]
mod n10_native_parent;

// A concrete class fixture belongs to its owner and links the full registry.
#[cfg(test)]
#[path = "../../bela-native-codegen/tests/ops/codegen_optim/native_allocator.rs"]
mod native_allocator_values;

// prep-N6: preserve the facade paths used by adapters and owned tests.
pub use bela_native_discrete::{coset, free_groups, rewriting};

// prep-N6: execute the beside-model tests with the facade's full table link.
#[cfg(test)]
#[path = "../tests/unit/facade/free_group_owner_tests.rs"]
mod n6_free_group_tests;
// prep-N12: owner-local tests link the real facade registry, without sentinels.
#[cfg(test)]
#[path = "../../bela-native-calculus/src/ops/calculus/derivative_tests.rs"]
mod prep_n12_derivative_tests;
// prep-N5: owner layout/record compatibility exports.
pub use bela_native_physics::{physics_data, record};

// prep-N5: physics protocol goldens use the same complete table as production.
#[cfg(test)]
#[path = "../../bela-native-physics/tests/physics_data/protocols.rs"]
mod n5_physics_data_tests;
// prep-N4: compatibility export for existing adapter/area readers.
#[cfg(not(test))]
pub use bela_native_tensor_support::arrays;

pub use bela_native_matrix_support::matrix_support;

// N16.1 owner readers execute against the real, complete facade registry.
#[cfg(test)]
#[path = "../../bela-native-polys/tests/runtime/context.rs"]
mod n16_1_bridge_tests;

#[cfg(test)]
#[path = "../../bela-native-polys/tests/runtime/moved_base.rs"]
mod n16_moved_base_tests;

// N16 owner-local compatibility exports keep the facade's existing paths.
pub use bela_native_polys::{
    CtxPolysExt, Element, GroebnerValue, HostPolysExt, IdealValue, ModuleElementKind,
    ModuleElementValue, PolyValue, ValueExt, dense_fraction_format, dense_polynomial, elements,
    models, value,
};

#[cfg(feature = "schema-shadow")]
pub use ops::schema_shadow;

#[cfg(test)]
#[path = "../tests/unit/facade/contributed_tests.rs"]
mod contributed;

#[doc(hidden)]
pub use bela_native_codegen::regression as regression_internal;
#[doc(hidden)]
pub use bela_native_physics::legacy_control;

#[doc(hidden)]
pub use bela_native_physics::legacy_mechanics;

#[doc(hidden)]
pub use bela_native_logic::borrowed_dpll;
