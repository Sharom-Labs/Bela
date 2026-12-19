//! The entries of SymPy's roots: Python ints, SymPy Rationals or floats.

use std::ops::Neg;

use super::error::{Error, Result, py_index};

/// One coordinate of a root, keeping the Python type SymPy gives it:
/// `[1, -1, 0]` holds ints, the half-integral roots of E and F hold
/// `Rational(±1, 2)` and the first simple root of E holds floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scalar {
    /// A Python `int`.
    Int(i64),
    /// A SymPy `Rational(p, q)`, in lowest terms with `q > 1`.
    Rational(i64, i64),
    /// A Python `float`.
    Float(f64),
}

/// A root: its coordinates, as SymPy's list.
pub type Root = Vec<Scalar>;

impl Scalar {
    /// `S.Half`.
    pub const HALF: Scalar = Scalar::Rational(1, 2);
    /// `Rational(-1, 2)`.
    pub const NEG_HALF: Scalar = Scalar::Rational(-1, 2);
}

impl From<i64> for Scalar {
    fn from(v: i64) -> Self {
        Scalar::Int(v)
    }
}

impl Neg for Scalar {
    type Output = Scalar;

    /// `-x`, of the same type.
    fn neg(self) -> Scalar {
        match self {
            Scalar::Int(v) => Scalar::Int(-v),
            Scalar::Rational(p, q) => Scalar::Rational(-p, q),
            Scalar::Float(v) => Scalar::Float(-v),
        }
    }
}

/// `[0]*len`.
pub(crate) fn zeros(len: usize) -> Root {
    vec![Scalar::Int(0); len]
}

/// Python's `root[i] = v`, negative indices counting from the end.
pub(crate) fn set(root: &mut [Scalar], i: i64, v: impl Into<Scalar>) -> Result<()> {
    let k = py_index(i, root.len()).ok_or_else(Error::list_assignment)?;
    root[k] = v.into();
    Ok(())
}
