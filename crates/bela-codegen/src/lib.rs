//! Common subexpression elimination, the straight-line program IR, and the
//! C++ and Python emitters.
//!
//! SymPy's `sympy.codegen`: the AST of code (`Assignment`, `CodeBlock`,
//! `For`, `Variable`, `FunctionDefinition`, the type system, ... and the
//! C, C++, Fortran, Python and NumPy specific nodes), as
//! `Compound::Ext` family-97 nodes.
//!
//! - [`classes`]: the classes and their hierarchy (in the kernel, with
//!   [`fields`] and [`print`]: `crate`).
//! - [`fields`]: the fields of the `Token` classes.
//! - [`token`]: constructing the nodes (`Token.__new__`, ...).
//! - [`types`]: the methods of the `Type` classes.
//! - [`block`]: `CodeBlock`'s assignments and `topological_sort`.
//! - [`print`]: their `str` and `repr`.
//!
//! The code follows SymPy 1.14's `sympy/codegen`. Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
//!
//! Codegen class metadata staged for merge into its existing owner.
//!
//! Residual codegen algorithms staged for `bela-codegen`.
//!
//! Batched/reverse Jacobians staged for the existing bela-codegen crate.
#[allow(unused_imports)]
use crate::prelude::*;

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod cse;
pub mod emit;
pub mod fewest_operations;
mod graph;
pub mod program;

pub use cse::{Cse, cse};
pub use emit::{CppOptions, PyModule, PythonOptions, to_cpp, to_python};
pub use program::{Code, Flops, Program, ProgramOptions};

// From the kernel's `codegen` module.
pub mod algorithms;
pub mod block;
pub mod fnodes;
pub mod rewriting;
pub mod token;
pub mod types;

pub use crate::metadata::{CodegenClass, classes, codegen_class, fields, print};
pub use token::{Arg, CgError, CgResult, CoreEnv, Env};

pub mod optimization;

pub mod legacy;

// From the kernel's `codegen_class` module.
pub mod metadata;
pub use metadata::*;

// From the kernel's `codegen_leaves` module.
pub mod codegen_fns;
pub mod cse_diff;
mod function_install;

pub use function_install::install;

// From the kernel's `jacobian_algorithms` module.
pub mod jacobian;
pub use jacobian::{JacobianMode, jacobian};

#[cfg(test)]
mod registered_defaults_test;
#[cfg(test)]
mod test_support;
