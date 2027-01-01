//! The kernel side of SymPy's `Integral` class: its hints, construction
//! and the class methods the kernel's operations call (`_eval_is_zero`,
//! `_eval_derivative`, `_eval_simplify`, `_eval_nseries`,
//! `_eval_as_leading_term`), and the hook through which kernel code
//! evaluates an integral ([`doit`]). The integration algorithms live in
//! `bela-integrals`, which registers `Integral.doit`
//! (`docs/design/core-architecture.md`, section 17).

mod claim;
mod density;
mod derivative;
mod hints;
mod hook;
mod node;
mod series;
mod simplify;

pub(crate) use claim::claim_holds;
pub use density::{is_density, of_density, set_density};
pub use hints::{Conds, IntegralHints};
pub use hook::{
    DoitFn, Singular, SingularFn, doit, register_doit, register_singular_points, singular_points,
};

use crate::expr::{Expr, Node};

/// Whether `e` is an `Integral`.
pub fn is_integral(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(k, _) if k.is_integral())
}
