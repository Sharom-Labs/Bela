//! Commutative algebra over the old polynomial rings
//! (`sympy.polys.agca` with `sympy.polys.domains.old_polynomialring`,
//! `old_fractionfield` and `quotientring`): the rings, their ideals,
//! modules and module homomorphisms.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

pub mod hom;
pub mod ideal;
pub mod module;
pub mod order;
pub mod ring;
pub mod submodule;

pub use module::{Input, ModKind, Module, Vector};
pub use order::Order;
pub use ring::{AgcaRing, OldRing, QuotRing, convert_out, old_frac_field, old_poly_ring};
