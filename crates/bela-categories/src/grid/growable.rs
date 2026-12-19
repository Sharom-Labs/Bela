//! A grid of cells that can grow by a row or a column on each side
//! (SymPy's `_GrowableGrid`).

use crate::{Error, Result};

/// A `height` x `width` grid, indexed `(row, column)`. Indices may be
/// negative, counting from the end, as Python's lists are.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid<T> {
    width: usize,
    height: usize,
    rows: Vec<Vec<T>>,
}

impl<T: Clone + Default> Grid<T> {
    /// A grid of empty (default) cells.
    pub fn new(width: usize, height: usize) -> Grid<T> {
        Grid {
            width,
            height,
            rows: vec![vec![T::default(); width]; height],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    fn at(len: usize, i: i64) -> Result<usize> {
        let k = if i < 0 { i + len as i64 } else { i };
        if k < 0 || k >= len as i64 {
            return Err(Error::Index("list index out of range".into()));
        }
        Ok(k as usize)
    }

    /// `grid[i, j]`.
    pub fn get(&self, i: i64, j: i64) -> Result<&T> {
        let row = &self.rows[Self::at(self.rows.len(), i)?];
        Ok(&row[Self::at(row.len(), j)?])
    }

    /// `grid[i, j] = value`.
    pub fn set(&mut self, i: i64, j: i64, value: T) -> Result<()> {
        let i = Self::at(self.rows.len(), i)?;
        let row = &mut self.rows[i];
        let j = Self::at(row.len(), j)?;
        row[j] = value;
        Ok(())
    }

    pub fn append_row(&mut self) {
        self.height += 1;
        self.rows.push(vec![T::default(); self.width]);
    }

    pub fn append_column(&mut self) {
        self.width += 1;
        for row in &mut self.rows {
            row.push(T::default());
        }
    }

    pub fn prepend_row(&mut self) {
        self.height += 1;
        self.rows.insert(0, vec![T::default(); self.width]);
    }

    pub fn prepend_column(&mut self) {
        self.width += 1;
        for row in &mut self.rows {
            row.insert(0, T::default());
        }
    }

    /// The rows, top to bottom.
    pub fn rows(&self) -> &[Vec<T>] {
        &self.rows
    }

    /// The cells with their coordinates, row by row.
    pub fn cells(&self) -> impl Iterator<Item = ((i64, i64), &T)> {
        self.rows.iter().enumerate().flat_map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(move |(j, c)| ((i as i64, j as i64), c))
        })
    }

    /// The grid with rows and columns swapped.
    pub fn transposed(&self) -> Grid<T> {
        let mut t = Grid::new(self.height, self.width);
        for (i, row) in self.rows.iter().enumerate() {
            for (j, c) in row.iter().enumerate() {
                t.rows[j][i] = c.clone();
            }
        }
        t
    }
}
