//! Combinatorics, ported from SymPy's `sympy.combinatorics`: permutations
//! in array form, permutation groups and their algorithms (Schreier-Sims,
//! orbits, stabilizers, series, cosets, ...), the named groups, and the
//! smaller combinatorial objects (partitions, subsets, Gray codes, Prufer
//! sequences, ...).
//!
//! A permutation is its array form, a `Vec<usize>` mapping `i` to `a[i]`.
//! Products follow SymPy's convention: `p*q` applies `p` first, so its
//! array form is `[q[p[i]] for i]`, and `rmul(a, b)` is `[a[b[i]] for i]`.
//!
//! Functions return `Err` with SymPy's message where SymPy raises; the
//! error kind ([`ErrorKind`]) says which Python exception that is.
//!
//! SymPy's results sometimes depend on the iteration order of Python sets
//! and on its random module; [`pyset`] reproduces CPython's set layout and
//! [`Rand`] is the source of random numbers (the bindings draw them from
//! Python's generator, so seeded runs take SymPy's steps).

pub mod coset_table;
pub mod fp_groups;
pub mod free_groups;
pub mod galois;
pub mod graycode;
pub mod group;
pub mod group_numbers;
pub mod homomorphisms;
pub mod interrupt;
pub mod iterables;
pub mod partitions;
pub mod pc_groups;
pub mod perm;
pub mod polyhedron;
pub mod prufer;
pub mod pyset;
pub mod rewriting;
pub mod schur;
pub mod slim_cb1_gray;
pub mod slim_cb1_group;
pub mod slim_cb1_perm;
pub mod slim_cb1_prufer;
pub mod subsets;
pub mod tensor_can;
pub mod testutil;

/// The Python exception a failure corresponds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Value,
    Type,
    NotImplemented,
    Index,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

impl Error {
    pub fn value(m: impl Into<String>) -> Error {
        Error {
            kind: ErrorKind::Value,
            message: m.into(),
        }
    }
    pub fn type_(m: impl Into<String>) -> Error {
        Error {
            kind: ErrorKind::Type,
            message: m.into(),
        }
    }
    pub fn not_implemented(m: impl Into<String>) -> Error {
        Error {
            kind: ErrorKind::NotImplemented,
            message: m.into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A source of random integers: `randrange(n)` is uniform in `0..n`, as
/// Python's `randrange(n)` (and `choice(seq)` is `seq[randrange(len)]`).
pub trait Rand {
    fn randrange(&mut self, n: &num_bigint::BigInt) -> Result<num_bigint::BigInt>;

    fn below(&mut self, n: usize) -> Result<usize> {
        use num_traits::ToPrimitive as _;
        let r = self.randrange(&num_bigint::BigInt::from(n))?;
        r.to_usize()
            .ok_or_else(|| Error::value("random value out of range"))
    }
}
