//! The summation subsystem (`sympy.concrete`): `Sum.doit` and `summation`,
//! `Product.doit` and `product`, sums and products of Kronecker deltas,
//! and the convergence tests of sums and products.
//!
//! The kernel keeps what construction and the generic operations need of
//! the `Sum` and `Product` classes (`build::concrete`: `ExprWithLimits`,
//! its substitution, derivative, free symbols and facts; `build::sumsimp`:
//! their `_eval_simplify`; `build::gosper`: Gosper's algorithm, also used
//! by `evalf` and `rsolve`). It evaluates `Sum` and `Product` nodes
//! through the hook this module registers (`build::concrete_doit`), so
//! that this module can leave the kernel as `bela-concrete`.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

mod install;

pub mod certified_summation;
pub mod convergence;
pub mod delta;
pub mod products;
pub mod summations;

#[cfg(test)]
mod test_support;

pub use install::install;

pub mod slim_ca1;
