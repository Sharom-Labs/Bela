//! Native elementwise callback protocols for explicit matrices (SymPy 1.14).
use super::Matrix;
use crate::hash::ExprMap;
use crate::{Context, Expr, Result};

impl Matrix {
    /// Construct entries from symbolic integer coordinates in row-major order.
    /// Stop at the first callback error; an empty shape never calls the host.
    pub fn from_callback(
        c: &Context,
        rows: usize,
        cols: usize,
        mut f: impl FnMut(&Expr, &Expr) -> Result<Expr>,
    ) -> Result<Self> {
        let size = rows.checked_mul(cols).ok_or_else(|| {
            crate::Error::InvalidArgument("matrix size exceeds address space".into())
        })?;
        let mut data = Vec::new();
        data.try_reserve_exact(size).map_err(|_| {
            crate::Error::InvalidArgument("matrix allocation exceeds address space".into())
        })?;
        if size != 0 {
            for row in 0..rows {
                let i = c.integer(num_bigint::BigInt::from(row));
                for col in 0..cols {
                    data.push(f(&i, &c.integer(num_bigint::BigInt::from(col)))?);
                }
            }
        }
        Ok(Self::new(rows, cols, data))
    }
    /// SparseMatrix's distinct public protocol maps stored positions exactly
    /// once, never probes zero, and does not cache repeated values.
    pub fn applyfunc_sparse(
        &self,
        c: &Context,
        order: &[(usize, usize)],
        mut f: impl FnMut(&Expr) -> Result<crate::matrix_data::image::Image>,
    ) -> Result<Self> {
        let mut data = vec![c.zero(); self.data.len()];
        for &(row, col) in order {
            if row >= self.rows || col >= self.cols {
                return Err(crate::Error::Index(
                    "matrix callback coordinate out of range".into(),
                ));
            }
            let i = row * self.cols + col;
            let image = f(&self.data[i])?;
            if !image.equal_zero {
                data[i] = image.expression;
            }
        }
        Ok(Self::new(self.rows, self.cols, data))
    }
    /// Map stored entries in row-major order, caching the last callback result
    /// for repeated source expressions. Probe zero after the stored entries,
    /// and only when a zero occurs. These details are observable with stateful f.
    pub fn applyfunc(&self, c: &Context, f: impl FnMut(&Expr) -> Result<Expr>) -> Result<Self> {
        self.applyfunc_ordered(c, None, f)
    }
    /// Optional coordinates carry the host's stored-entry insertion order.
    pub fn applyfunc_ordered(
        &self,
        c: &Context,
        order: Option<&[(usize, usize)]>,
        f: impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Self> {
        Ok(Self::new(
            self.rows,
            self.cols,
            self.map_callback(c, order, f)?,
        ))
    }
    /// The dense callback protocol with arbitrary host-independent payloads.
    /// Repeated source entries keep the last image; zero is probed last.
    pub fn map_callback<T: Clone>(
        &self,
        c: &Context,
        order: Option<&[(usize, usize)]>,
        mut f: impl FnMut(&Expr) -> Result<T>,
    ) -> Result<Vec<T>> {
        let zero = c.zero();
        let mut mapped = ExprMap::default();
        let mut stored = 0;
        let mut visit = |index: usize| -> Result<()> {
            let value = &self.data[index];
            if *value != zero {
                mapped.insert(value.clone(), f(value)?);
                stored += 1;
            }
            Ok(())
        };
        if let Some(order) = order {
            for &(row, col) in order {
                if row >= self.rows || col >= self.cols {
                    return Err(crate::Error::Index(
                        "matrix callback coordinate out of range".into(),
                    ));
                }
                visit(row * self.cols + col)?;
            }
        } else {
            for index in 0..self.data.len() {
                visit(index)?;
            }
        }
        let fill = if stored < self.data.len() {
            Some(f(&zero)?)
        } else {
            None
        };
        let data = self
            .data
            .iter()
            .map(|value| {
                if *value == zero {
                    fill.clone().ok_or_else(|| {
                        crate::Error::InvalidArgument("missing zero callback image".into())
                    })
                } else {
                    mapped.get(value).cloned().ok_or_else(|| {
                        crate::Error::InvalidArgument("incomplete matrix callback order".into())
                    })
                }
            })
            .collect::<Result<_>>()?;
        Ok(data)
    }
}

#[cfg(test)]
#[path = "callback/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "callback/construction_tests.rs"]
mod construction_tests;
