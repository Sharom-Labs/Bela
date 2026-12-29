//! The sets of `sympy/sets/fancysets.py` built on other sets: `ImageSet`
//! (the image of sets under a `Lambda`) and the complex regions
//! (`CartesianComplexRegion`, `PolarComplexRegion`), with `imageset` and
//! the `_set_function` handlers of `sympy/sets/handlers/functions.py`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod complex_region;
pub mod image_contains;
pub mod image_intersection;
pub(crate) mod image_interval;
pub mod imageset;
pub mod normalize_theta;
pub mod set_function;

use crate::expr::{Compound, Expr, Node};
pub use crate::set_node::is_imageset;

/// `isinstance(e, ComplexRegion)` (`S.Complexes` included).
pub(crate) fn is_complex_region(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            Compound::CartesianComplexRegion | Compound::PolarComplexRegion | Compound::Complexes,
            _
        )
    )
}
