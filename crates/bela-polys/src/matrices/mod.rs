//! Matrices over domains (`sympy/polys/matrices/`): the dense (`DDM`) and
//! sparse (`SDM`) representations and their algorithms, step for step as
//! SymPy computes them so that results (including inexact ones) agree.

pub mod charpoly;
pub mod ddm;
pub mod dense;
pub mod domainmatrix;
pub mod frac_rref;
pub mod lll;
pub mod modrref;
pub mod normalforms;
pub mod rref;
pub mod sdm;
pub mod sparse;

use std::collections::BTreeMap;
use std::fmt;

use crate::domain::{Coef, Dom, PolyError};

/// A dense matrix: a list of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct DMat {
    pub rows: usize,
    pub cols: usize,
    pub dom: Dom,
    pub a: Vec<Vec<Coef>>,
}

/// A sparse row: the nonzero elements by column.
pub type SRow = BTreeMap<usize, Coef>;

/// A sparse matrix: the nonzero rows by index.
#[derive(Clone, Debug, PartialEq)]
pub struct SMat {
    pub rows: usize,
    pub cols: usize,
    pub dom: Dom,
    pub a: BTreeMap<usize, SRow>,
}

/// A matrix in either format (a `DomainMatrix`'s `rep`).
#[derive(Clone, Debug, PartialEq)]
pub enum Rep {
    Dense(DMat),
    Sparse(SMat),
}

/// The errors of `sympy.polys.matrices.exceptions` (and the domain errors
/// the algorithms meet).
#[derive(Clone, Debug, PartialEq)]
pub enum DMError {
    BadInput(String),
    Domain(String),
    NotAField(String),
    Format(String),
    NonInvertible(String),
    Rank(String),
    Shape(String),
    NonSquare(String),
    Value(String),
    /// A plain `ValueError`.
    PyValue(String),
    /// A plain `TypeError`.
    PyType(String),
    /// `NotImplementedError`.
    NotImplemented(String),
    /// `ZeroDivisionError`.
    ZeroDivision(String),
    /// An error of the domain arithmetic.
    Poly(PolyError),
}

impl fmt::Display for DMError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DMError::Poly(e) => write!(f, "{e}"),
            DMError::BadInput(m)
            | DMError::Domain(m)
            | DMError::NotAField(m)
            | DMError::Format(m)
            | DMError::NonInvertible(m)
            | DMError::Rank(m)
            | DMError::Shape(m)
            | DMError::NonSquare(m)
            | DMError::Value(m)
            | DMError::PyValue(m)
            | DMError::PyType(m)
            | DMError::NotImplemented(m)
            | DMError::ZeroDivision(m) => write!(f, "{m}"),
        }
    }
}

impl From<PolyError> for DMError {
    fn from(e: PolyError) -> DMError {
        DMError::Poly(e)
    }
}

/// An LU decomposition `(L, U, swaps)`.
pub type Lu<M> = (M, M, Vec<(usize, usize)>);

pub type DMResult<T> = Result<T, DMError>;

impl DMat {
    pub fn new(a: Vec<Vec<Coef>>, rows: usize, cols: usize, dom: Dom) -> DMat {
        DMat { rows, cols, dom, a }
    }

    pub fn shape(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    pub fn zeros(rows: usize, cols: usize, dom: &Dom) -> DMat {
        DMat::new(vec![vec![dom.zero(); cols]; rows], rows, cols, dom.clone())
    }

    pub fn eye(rows: usize, cols: usize, dom: &Dom) -> DMat {
        let mut m = DMat::zeros(rows, cols, dom);
        for i in 0..rows.min(cols) {
            m.a[i][i] = dom.one();
        }
        m
    }

    /// The same entries over another domain (`a.domain` is replaced).
    pub fn with_dom(mut self, dom: Dom) -> DMat {
        self.dom = dom;
        self
    }

    pub fn to_sparse(&self) -> SMat {
        let mut a = BTreeMap::new();
        for (i, row) in self.a.iter().enumerate() {
            let r: SRow = row
                .iter()
                .enumerate()
                .filter(|(_, e)| !e.is_zero())
                .map(|(j, e)| (j, e.clone()))
                .collect();
            if !r.is_empty() {
                a.insert(i, r);
            }
        }
        SMat::new(a, self.rows, self.cols, self.dom.clone())
    }
}

impl SMat {
    pub fn new(a: BTreeMap<usize, SRow>, rows: usize, cols: usize, dom: Dom) -> SMat {
        SMat { rows, cols, dom, a }
    }

    pub fn shape(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    pub fn zeros(rows: usize, cols: usize, dom: &Dom) -> SMat {
        SMat::new(BTreeMap::new(), rows, cols, dom.clone())
    }

    pub fn eye(rows: usize, cols: usize, dom: &Dom) -> SMat {
        let a = (0..rows.min(cols))
            .map(|i| (i, BTreeMap::from([(i, dom.one())])))
            .collect();
        SMat::new(a, rows, cols, dom.clone())
    }

    pub fn to_dense(&self) -> DMat {
        let mut m = DMat::zeros(self.rows, self.cols, &self.dom);
        for (&i, row) in &self.a {
            for (&j, e) in row {
                m.a[i][j] = e.clone();
            }
        }
        m
    }

    /// The number of nonzero elements.
    pub fn nnz(&self) -> usize {
        self.a.values().map(BTreeMap::len).sum()
    }
}

impl Rep {
    pub fn shape(&self) -> (usize, usize) {
        match self {
            Rep::Dense(m) => m.shape(),
            Rep::Sparse(m) => m.shape(),
        }
    }

    pub fn dom(&self) -> &Dom {
        match self {
            Rep::Dense(m) => &m.dom,
            Rep::Sparse(m) => &m.dom,
        }
    }

    pub fn is_dense(&self) -> bool {
        matches!(self, Rep::Dense(_))
    }

    pub fn to_dense(&self) -> DMat {
        match self {
            Rep::Dense(m) => m.clone(),
            Rep::Sparse(m) => m.to_dense(),
        }
    }

    pub fn to_sparse(&self) -> SMat {
        match self {
            Rep::Dense(m) => m.to_sparse(),
            Rep::Sparse(m) => m.clone(),
        }
    }
}
