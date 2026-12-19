//! A square matrix with SymPy's `Matrix` indexing, for the Cartan matrices
//! and the Weyl group matrices that SymPy fills in entry by entry.

use super::error::{Error, Result, py_index};

/// An `n`×`n` matrix in row-major order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid<T> {
    pub n: usize,
    pub data: Vec<T>,
}

impl<T: Clone> Grid<T> {
    /// `c * eye(n)`, with `zero` off the diagonal.
    pub fn diagonal(n: usize, zero: T, c: T) -> Self {
        let mut data = vec![zero; n * n];
        for i in 0..n {
            data[i * n + i] = c.clone();
        }
        Grid { n, data }
    }

    /// From the rows, which must all have as many entries as there are rows.
    pub fn from_rows(rows: Vec<Vec<T>>) -> Self {
        let n = rows.len();
        debug_assert!(rows.iter().all(|r| r.len() == n));
        Grid {
            n,
            data: rows.into_iter().flatten().collect(),
        }
    }

    /// SymPy's `m[i, j] = v`: negative indices count from the end, and an
    /// index out of range is SymPy's `IndexError` (the row checked first).
    pub fn set(&mut self, i: i64, j: i64, v: T) -> Result<()> {
        let r = py_index(i, self.n).ok_or_else(|| Error::matrix_index(i))?;
        let c = py_index(j, self.n).ok_or_else(|| Error::matrix_index(j))?;
        self.data[r * self.n + c] = v;
        Ok(())
    }

    pub fn get(&self, i: usize, j: usize) -> &T {
        &self.data[i * self.n + j]
    }

    /// The rows, as lists.
    pub fn rows(&self) -> Vec<Vec<T>> {
        self.data.chunks(self.n.max(1)).map(<[T]>::to_vec).collect()
    }
}
