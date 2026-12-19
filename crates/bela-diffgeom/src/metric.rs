//! Coordinate-dependent functions of a metric (a symmetric two-form): its
//! matrix, its Christoffel symbols and its Riemann and Ricci tensors.
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{Array, Dg, Role, Rows, value_error};
use crate::error::Result;
use crate::expr::Expr;
use crate::matrix_data::Matrix;

impl Dg<'_> {
    /// The single coordinate system of the fields of `e`.
    fn single_coords(&self, e: &Expr) -> Result<Expr> {
        let systems = self.find_coords(e);
        if systems.len() != 1 {
            return Err(value_error(
                "The input expression concerns more than one coordinate systems, hence \
                 there is no unambiguous way to choose a coordinate system for the matrix.",
            ));
        }
        Ok(systems[0].clone())
    }

    /// `twoform_to_matrix(expr)`: `M[i, j] = expr(e_j, e_i)` for the base
    /// vectors `e_i` of its coordinate system.
    pub fn twoform_to_matrix(&self, expr: &Expr) -> Result<Rows> {
        if self.covariant_order(expr, false)? != 2 || self.contravariant_order(expr, false)? != 0 {
            return Err(value_error("The input expression is not a two-form."));
        }
        let cs = self.single_coords(expr)?;
        let vectors = self.base_fields(&cs, Role::BaseVectorField)?;
        let expr = self.c.expand(expr)?;
        vectors
            .iter()
            .map(|v2| {
                vectors
                    .iter()
                    .map(|v1| self.rcall(&expr, &[Some(v1.clone()), Some(v2.clone())]))
                    .collect()
            })
            .collect()
    }

    /// `matrix.is_symmetric()`: the entries of `M - M.T` are zero, after
    /// expansion.
    fn is_symmetric(&self, m: &Rows) -> Result<bool> {
        let mut all_zero = true;
        let mut diffs = vec![];
        for (i, row) in m.iter().enumerate() {
            for (j, e) in row.iter().enumerate() {
                let d = self.add2(e, &self.times(-1, &m[j][i])?)?;
                if !is_int_zero(&d) {
                    all_zero = false;
                }
                diffs.push(d);
            }
        }
        if all_zero {
            return Ok(true);
        }
        for d in diffs {
            if !self.c.expand(&d)?.is_zero() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `metric_to_Christoffel_1st(expr)`: `[i, j, k]`.
    pub fn christoffel_1st(&self, expr: &Expr) -> Result<Array> {
        let m = self.twoform_to_matrix(expr)?;
        if !self.is_symmetric(&m)? {
            return Err(value_error(
                "The two-form representing the metric is not symmetric.",
            ));
        }
        let cs = self.single_coords(expr)?;
        let n = self.dim(&cs)?;
        let deriv = self
            .base_fields(&cs, Role::BaseVectorField)?
            .iter()
            .map(|d| {
                m.iter()
                    .map(|row| row.iter().map(|e| self.rcall_vector(d, e)).collect())
                    .collect::<Result<Rows>>()
            })
            .collect::<Result<Vec<_>>>()?;
        let two = self.c.integer(2);
        // dv(d, i, j) = e_d(M[i, j])
        let dv = |d: usize, i: usize, j: usize| &deriv[d][i][j];
        let mut flat = vec![];
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let s = self.add2(dv(k, i, j), dv(j, i, k))?;
                    let s = self.c.sub(&s, dv(i, j, k))?;
                    flat.push(self.c.div(&s, &two)?);
                }
            }
        }
        Ok((flat, vec![n, n, n]))
    }

    /// `v(e)` for a base vector field.
    fn rcall_vector(&self, v: &Expr, e: &Expr) -> Result<Expr> {
        self.call_vector_field(v, Some(e))
    }

    /// `metric_to_Christoffel_2nd(expr)`: `[i, j, k]`.
    pub fn christoffel_2nd(&self, expr: &Expr) -> Result<Array> {
        let (ch1, _) = self.christoffel_1st(expr)?;
        let cs = self.single_coords(expr)?;
        let n = self.dim(&cs)?;
        // The inverse of the matrix, computed with the base scalar fields
        // replaced by the coordinate symbols.
        let m = self.twoform_to_matrix(expr)?;
        let mut fields: Vec<Expr> = vec![];
        for e in m.iter().flatten() {
            for f in self.atoms(e, Role::BaseScalarField) {
                if !fields.contains(&f) {
                    fields.push(f);
                }
            }
        }
        fields.sort_by_key(crate::order::sort_key);
        let dums = self.coord_symbols(&cs)?;
        let k = fields.len().min(dums.len());
        let (fields, dums) = (&fields[..k], &dums[..k]);
        let data = m
            .iter()
            .flatten()
            .map(|e| self.subs_zip(e, fields, dums))
            .collect::<Result<Vec<_>>>()?;
        let inv = self
            .c
            .matrix_inv(&Matrix::new(n, n, data))
            .map_err(|e| value_error(e.to_string()))?;
        let inv = inv
            .data
            .iter()
            .map(|e| self.subs_zip(e, dums, fields))
            .collect::<Result<Vec<_>>>()?;
        let mut flat = vec![];
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let terms = (0..n)
                        .map(|l| self.mul2(&inv[i * n + l], &ch1[(l * n + j) * n + k]))
                        .collect::<Result<Vec<_>>>()?;
                    flat.push(self.c.add(terms)?);
                }
            }
        }
        Ok((flat, vec![n, n, n]))
    }

    /// `metric_to_Riemann_components(expr)`: `[rho, sig, mu, nu]`.
    pub fn riemann_components(&self, expr: &Expr) -> Result<Array> {
        let (ch, _) = self.christoffel_2nd(expr)?;
        let cs = self.single_coords(expr)?;
        let n = self.dim(&cs)?;
        let vectors = self.base_fields(&cs, Role::BaseVectorField)?;
        let at = |i: usize, j: usize, k: usize| &ch[(i * n + j) * n + k];
        // deriv[i][j][k][d] = e_d(ch[i, j, k])
        let mut deriv = vec![];
        for e in &ch {
            for d in &vectors {
                deriv.push(self.rcall_vector(d, e)?);
            }
        }
        let dv = |i: usize, j: usize, k: usize, d: usize| &deriv[((i * n + j) * n + k) * n + d];
        let mut flat = vec![];
        for rho in 0..n {
            for sig in 0..n {
                for mu in 0..n {
                    for nu in 0..n {
                        let a = self.c.sub(dv(rho, sig, nu, mu), dv(rho, sig, mu, nu))?;
                        let terms = (0..n)
                            .map(|l| {
                                let p = self.mul2(at(rho, l, mu), at(l, sig, nu))?;
                                let q = self.mul2(at(rho, l, nu), at(l, sig, mu))?;
                                self.c.sub(&p, &q)
                            })
                            .collect::<Result<Vec<_>>>()?;
                        flat.push(self.add2(&a, &self.c.add(terms)?)?);
                    }
                }
            }
        }
        Ok((flat, vec![n, n, n, n]))
    }

    /// `metric_to_Ricci_components(expr)`: `[i, j]`.
    pub fn ricci_components(&self, expr: &Expr) -> Result<Array> {
        let (r, _) = self.riemann_components(expr)?;
        let cs = self.single_coords(expr)?;
        let n = self.dim(&cs)?;
        let at = |a: usize, b: usize, c: usize, d: usize| r[((a * n + b) * n + c) * n + d].clone();
        let mut flat = vec![];
        for i in 0..n {
            for j in 0..n {
                flat.push(self.c.add((0..n).map(|k| at(k, i, k, j)))?);
            }
        }
        Ok((flat, vec![n, n]))
    }
}

/// `Integer(0)` (SymPy's sparse matrices don't store it).
fn is_int_zero(e: &Expr) -> bool {
    matches!(e.as_number(), Some(crate::Number::Integer(i)) if i.is_zero())
}
