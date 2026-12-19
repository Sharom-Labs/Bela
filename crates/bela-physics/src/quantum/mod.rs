//! Quantum mechanics (`sympy.physics.quantum`): Hilbert spaces, operators,
//! states, inner, outer and tensor products, commutators and `qapply`.
//! Ported from SymPy 1.14 (BSD-3-Clause), `physics/quantum/`.
//!
//! The classes are user classes to the core (opaque nodes, see
//! [`crate::opaque`]): SymPy's quantum classes are meant to be subclassed
//! (`class Foo(Operator)` with `_eval_commutator_Bar` methods), so each
//! Python class, built in or not, is its own [`OpaqueClass`]. The Python
//! package registers every class with the built-in quantum classes of its
//! MRO ([`QRole`]) and the methods a user class defines itself; the
//! algorithms here dispatch on the roles, and call back into Python (the
//! [`QuantumHost`]) for a user's methods.
//!
//! - [`registry`]: the classes, their roles and the host callbacks.
//! - [`qexpr`]: construction, labels and `dispatch_method`.
//! - [`hilbert`]: the Hilbert spaces.
//! - [`ops`]: daggers, inner and outer products, commutators.
//! - [`tensorproduct`]: `TensorProduct` and its expansion.
//! - [`transforms`]: the `Mul` and `Pow` constructor postprocessors.
//! - [`qapply`]: applying operators to states.
//! - [`print`]: the `str`, `repr`, LaTeX and pretty forms.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod boson;
pub mod cartesian;
pub mod cg;
pub mod cg_simp;
pub mod density;
mod ext;
pub mod fermion;
pub mod gate;
pub mod hilbert;
pub mod native;
pub mod operatorordering;
pub mod operatorset;
pub mod ops;
pub mod pauli;
pub mod piab;
pub mod print;
pub mod qapply;
pub mod qexpr;
pub mod qubit;
pub mod registry;
pub mod represent;
pub mod sho1d;
pub mod spin;
pub mod tensorproduct;
pub mod trace;
pub mod transforms;
pub mod wavefunction;

pub use registry::{
    Opts, QArg, QForeign, QInfo, QRole, QuantumHost, info, install_host, is, register_builtin,
    register_class, role,
};

use crate::Error;
use crate::error::foreign::{ExceptionKind, ForeignError, ForeignException};

/// The exceptions of `sympy.physics.quantum` raised by the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QErrorKind {
    QuantumError,
    HilbertSpaceError,
}

/// A quantum exception with its message.
#[derive(Debug)]
pub struct QException {
    pub kind: QErrorKind,
    pub message: String,
}

impl std::fmt::Display for QException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl ForeignException for QException {
    fn kind(&self) -> ExceptionKind {
        ExceptionKind::Other
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[allow(dead_code)]
pub(crate) fn q_error(kind: QErrorKind, message: impl Into<String>) -> Error {
    Error::Foreign(ForeignError::new(QException {
        kind,
        message: message.into(),
    }))
}

/// The quantum exception of an error, if it is one.
pub fn q_exception(e: &Error) -> Option<&QException> {
    match e {
        Error::Foreign(f) => f.payload().downcast_ref::<QException>(),
        _ => None,
    }
}

/// `sympy.physics.quantum.dagger` renames `adjoint` to `Dagger`
/// (`adjoint.__name__ = "Dagger"`) once it is loaded.
fn dagger() -> crate::ext::names::FuncAlias {
    static ALIAS: std::sync::OnceLock<crate::ext::names::FuncAlias> = std::sync::OnceLock::new();
    *ALIAS.get_or_init(|| crate::ext::names::register_func_alias(crate::Func::Adjoint, "Dagger"))
}

pub fn set_dagger_loaded() {
    set_dagger_name(true);
}

/// Whether `adjoint` prints as `Dagger` (test harnesses restore SymPy's
/// state before `sympy.physics.quantum.dagger` is imported).
pub fn set_dagger_name(loaded: bool) {
    crate::ext::names::set_func_alias(dagger(), loaded);
}

/// The name a function prints with.
pub fn func_name(f: crate::Func) -> &'static str {
    crate::ext::func_name(f)
}
