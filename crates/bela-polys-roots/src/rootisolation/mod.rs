//! Real and complex root isolation and refinement, from
//! `sympy/polys/rootisolation.py`.
//!
//! Real roots are isolated with the Vincent-Akritas-Strzebonski continued
//! fraction method ([`real`], [`refine`]); several polynomials' roots are
//! isolated together and kept apart in [`disjoin`]. Complex roots are
//! counted and isolated with the Collins-Krandick winding-number algorithm
//! ([`quadrants`], [`bisect`], [`complex`]). [`interval`] holds the
//! self-refining `RealInterval` and `ComplexInterval`.
//!
//! Every interval and refinement step matches SymPy's exactly, down to its
//! floating-point `math.log` in the LMQ root bound.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Signed as _;

pub mod bisect;
pub mod bounds;
pub mod complex;
pub mod disjoin;
pub mod interval;
pub mod quadrants;
pub mod real;
pub mod refine;
mod sturm_zz;
pub mod zpoly;

#[cfg(test)]
mod tests;

pub use bounds::{
    dup_cauchy_lower_bound, dup_cauchy_upper_bound, dup_mignotte_sep_bound_squared,
    dup_root_lower_bound, dup_root_upper_bound, dup_sturm,
};
pub use complex::{
    dup_count_complex_roots, dup_isolate_all_roots, dup_isolate_all_roots_sqf,
    dup_isolate_all_roots_sqf_blackbox, dup_isolate_complex_roots_sqf,
    dup_isolate_complex_roots_sqf_blackbox,
};
pub use disjoin::{dup_isolate_real_roots_list, dup_isolate_real_roots_list_basis};
pub use interval::{ComplexInterval, RealInterval, RootInterval};
pub use quadrants::{Exclude, Quad};
pub use real::{
    dup_count_real_roots, dup_isolate_real_roots, dup_isolate_real_roots_sqf,
    dup_isolate_real_roots_sqf_blackbox,
};
pub use refine::dup_refine_real_root;

/// `x.cmp(y)` by cross-multiplication. `Ratio`'s own `cmp` compares
/// continued-fraction expansions through repeated allocating divisions,
/// the larger part of refining complex roots.
pub(crate) fn qcmp(x: &BigRational, y: &BigRational) -> Ordering {
    let (xd, yd) = (x.denom(), y.denom());
    if xd == yd {
        let o = x.numer().cmp(y.numer());
        return if xd.is_negative() { o.reverse() } else { o };
    }
    let o = (x.numer() * yd).cmp(&(y.numer() * xd));
    if xd.is_negative() != yd.is_negative() {
        o.reverse()
    } else {
        o
    }
}

/// A Möbius transform `(a, b, c, d)`: `x -> (a*x + b)/(c*x + d)`.
pub type Mobius = [BigInt; 4];

/// An interval `(s, t)` with rational ends.
pub type Interval = (BigRational, BigRational);

/// A point `(re, im)` of the complex plane.
pub type Point = (BigRational, BigRational);

/// For a root shared by several polynomials: the index of each polynomial
/// having it, with its multiplicity there.
pub type Indices = BTreeMap<usize, usize>;

/// A real root of a list of polynomials, as `dup_isolate_real_roots_list`
/// gives with `basis=True`.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct IsolatedRoot {
    /// The isolating interval; `(hi, lo)` on a side traversed backwards.
    pub interval: Interval,
    pub indices: Indices,
    /// A square-free basis polynomial over `ZZ` having this root. Public
    /// real-root lists return an irreducible factor; internal rectangle
    /// edges only require a pairwise-coprime basis.
    pub basis: Arc<Vec<BigInt>>,
}
