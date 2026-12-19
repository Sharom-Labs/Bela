//! The Cartan matrices, filled in as SymPy's `cartan_matrix()` methods do:
//! `2*eye(n)` and then the off-diagonal entries one by one, so that the
//! ranks where SymPy indexes out of range (A1) fail the same way.

use super::cartan_type::{CartanType, Series};
use super::error::Result;
use super::grid::Grid;

impl CartanType {
    /// `cartan_matrix()`.
    pub fn cartan_matrix(&self) -> Result<Grid<i64>> {
        let n = self.n;
        if self.series == Series::F {
            return Ok(Grid::from_rows(vec![
                vec![2, -1, 0, 0],
                vec![-1, 2, -2, 0],
                vec![0, -1, 2, -1],
                vec![0, 0, -1, 2],
            ]));
        }
        if self.series == Series::G {
            return Ok(Grid::from_rows(vec![vec![2, -1], vec![-3, 2]]));
        }
        let mut m = Grid::diagonal(n as usize, 0, 2);
        let chain_end = match self.series {
            Series::D => n - 2,
            _ => n - 1,
        };
        let chain_start = if self.series == Series::E { 3 } else { 1 };
        for i in chain_start..chain_end {
            m.set(i, i + 1, -1)?;
            m.set(i, i - 1, -1)?;
        }
        match self.series {
            Series::A => {
                m.set(0, 1, -1)?;
                m.set(n - 1, n - 2, -1)?;
            }
            Series::B => {
                m.set(0, 1, -1)?;
                m.set(n - 2, n - 1, -2)?;
                m.set(n - 1, n - 2, -1)?;
            }
            Series::C => {
                m.set(0, 1, -1)?;
                m.set(n - 1, n - 2, -2)?;
            }
            Series::D => {
                m.set(n - 2, n - 3, -1)?;
                m.set(n - 3, n - 1, -1)?;
                m.set(n - 1, n - 3, -1)?;
                m.set(0, 1, -1)?;
            }
            _ => {
                m.set(0, 2, -1)?;
                m.set(2, 0, -1)?;
                m.set(1, 3, -1)?;
                m.set(3, 1, -1)?;
                m.set(2, 3, -1)?;
                m.set(n - 1, n - 2, -1)?;
            }
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn matrices() {
        let d = CartanType::new(Series::D, 4)
            .unwrap()
            .cartan_matrix()
            .unwrap();
        assert_eq!(
            d.data,
            [2, -1, 0, 0, -1, 2, -1, -1, 0, -1, 2, 0, 0, -1, 0, 2]
        );
        let e = CartanType::new(Series::E, 6)
            .unwrap()
            .cartan_matrix()
            .unwrap();
        assert_eq!(e.rows()[3], [0, -1, -1, 2, -1, 0]);
        let a1 = CartanType::new(Series::A, 1).unwrap().cartan_matrix();
        assert_eq!(a1, Err(Error::Index("Index out of range: a[1]".into())));
    }
}
