//! `sympy.physics.vector`: the computing steps of classical-mechanics
//! vectors over expressions.
//!
//! A Vector is a list of terms, each a column of three components and the
//! frame they are measured in (`Vector.args`, `[(Matrix([a, b, c]), N),
//! ...]`). Frames are opaque to these functions: a [`Frames`]
//! implementation names them and answers `a.dcm(b)`. The Python bindings
//! implement it over `ReferenceFrame` objects (whose public dictionaries
//! keep the orientation state); [`FrameGraph`] is the engine's own
//! registry, for callers without Python.
#[allow(unused_imports)]
use crate::prelude::*;
mod frames;
mod graph;
pub mod kinematics;
pub mod ops;
pub mod orient;
pub mod point;

pub use frames::{FrameGraph, FrameId, PointId};
pub use kinematics::{Kinematics, Relation};
pub use orient::{Arith, ROTATION_ORDERS, rotation_order};
pub use point::{PointRelation, Points, Theory};

use crate::{Error, Expr};

/// One term of a Vector: a column of three components in `frame`.
#[derive(Clone, Debug)]
pub struct Term<F> {
    pub col: Vec<Expr>,
    pub frame: F,
}

/// A Vector's terms.
pub type Terms<F> = Vec<Term<F>>;

/// The terms of a built Vector, each with whether its column was computed
/// (a sum of several) rather than taken from the input.
pub type Built<F> = Vec<(Term<F>, bool)>;

/// The frames a Vector's terms refer to.
pub trait Frames {
    /// A frame (cheap to clone).
    type Frame: Clone;
    /// The caller's error, which carries the engine's.
    type Err: From<Error>;
    /// Whether `a` and `b` are the same frame (identity).
    fn same(&self, a: &Self::Frame, b: &Self::Frame) -> bool;
    /// `a.dcm(b)`: the row-major entries of the 3x3 direction cosine
    /// matrix, and whether it is an `ImmutableDenseMatrix` (a frame's DCM
    /// with itself is a mutable identity).
    fn dcm(&mut self, a: &Self::Frame, b: &Self::Frame) -> Result<(Vec<Expr>, bool), Self::Err>;
    /// Whether a column component equals zero (`entry == 0`, the test of
    /// `Vector.__init__` dropping zero terms).
    fn is_zero(&mut self, e: &Expr) -> Result<bool, Self::Err>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;
    use crate::expr::Func;

    #[test]
    fn frame_graph_products() {
        let c = Context::new();
        let q = c.symbol("q");
        let cos = c.func(Func::Cos, std::slice::from_ref(&q)).unwrap();
        let sin = c.func(Func::Sin, std::slice::from_ref(&q)).unwrap();
        let (zero, one) = (c.integer(0), c.integer(1));
        let msin = c.mul([c.integer(-1), sin.clone()]).unwrap();
        let mut g = FrameGraph::new(&c);
        let n = g.add_frame("N");
        let a = g.add_frame("A");
        // A rotated about N.z by q: N.dcm(A).
        #[rustfmt::skip]
        let dcm = vec![
            cos.clone(), msin, zero.clone(),
            sin.clone(), cos.clone(), zero.clone(),
            zero.clone(), zero.clone(), one,
        ];
        g.set_dcm(a, n, dcm);
        let unit = |i: usize, f: FrameId| Term {
            col: (0..3).map(|j| c.integer(i64::from(i == j))).collect(),
            frame: f,
        };
        assert_eq!(c.pv_dot(&mut g, &[unit(0, a)], &[unit(0, n)]).unwrap(), cos);
        let w = c
            .pv_cross(&mut g, &[unit(0, a)], &[unit(1, n)])
            .unwrap()
            .unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].frame, n);
        assert_eq!(w[0].col, vec![zero.clone(), zero.clone(), cos.clone()]);
        let e = c.pv_express(&mut g, &[unit(0, a)], &n).unwrap().unwrap();
        assert_eq!(e[0].col, vec![cos, sin, zero]);
        let b = g.add_frame("B");
        assert!(g.dcm(n, b).is_err());
    }
}
