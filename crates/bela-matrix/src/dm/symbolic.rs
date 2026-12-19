//! Exact symbolic-domain shortcuts. Callers must retain custom callback paths.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

#[cfg(test)]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DmSymbolicContext {
    /// Default symbolic Bareiss determinant, over an exact polynomial or
    /// rational-function domain. Preserve the public small cases and SCC
    /// factorization: expanding the product of separate blocks changes form.
    fn matrix_det_polynomial(&self, m: &Matrix) -> MResult<Option<Expr>>;
    /// Fraction-free rref, followed by coefficient conversion and the same
    /// final dot-product simplification as the expression row reducer. The
    /// disabled intermediate-simplification context retains expression form.
    fn matrix_rref_polynomial(&self, m: &Matrix) -> MResult<Option<(Matrix, Vec<usize>)>>;
    /// Use the existing expression negation when building nullspace vectors:
    /// negating a polynomial coefficient in its domain gives a different AST.
    fn matrix_nullspace_polynomial(&self, m: &Matrix) -> MResult<Option<Vec<Matrix>>>;
    /// Fraction-free GE inverse over a supported exact symbolic domain.
    fn matrix_inverse_ge_polynomial(&self, m: &Matrix) -> MResult<Option<Matrix>>;
    /// Generic rank over independent commutative symbols. Unlike rref or
    /// nullspace this has no expression-form choice. Fraction-free reduction
    /// stays in the input domain until the pivot set is known.
    fn matrix_rank_polynomial(&self, m: &Matrix) -> MResult<Option<usize>>;
    /// `M.columnspace()` over independent commutative symbols: the columns
    /// of `M` at the pivots, which have no expression-form choice.
    fn matrix_columnspace_polynomial(&self, m: &Matrix) -> MResult<Option<Vec<Matrix>>>;
}

impl DmSymbolicContext for crate::Context {
    fn matrix_det_polynomial(&self, m: &Matrix) -> MResult<Option<Expr>> {
        if !m.is_square() || m.rows <= 3 {
            return Ok(None);
        }
        let Some(dm) = self.exact_symbolic_dm(m) else {
            return Ok(None);
        };
        let mut factors = vec![];
        for indices in self.matrix_scc(m)? {
            if indices.len() <= 3 {
                factors.push(self.matrix_det_method(
                    &m.extract(&indices, &indices),
                    super::super::DetMethod::Bareiss,
                )?);
                continue;
            }
            let n = indices.len();
            let dm_ref = &dm;
            let data = indices
                .iter()
                .flat_map(|&i| indices.iter().map(move |&j| dm_ref.get(i, j).clone()))
                .collect();
            let block = DM {
                rows: n,
                cols: n,
                data,
                dom: dm.dom.clone(),
            };
            let det = block.to_rep().det().map_err(dm_err)?;
            factors.push(coef_to_expr(self, &det));
        }
        Ok(Some(self.mul_(factors)))
    }
    fn matrix_rref_polynomial(&self, m: &Matrix) -> MResult<Option<(Matrix, Vec<usize>)>> {
        if m.rows < 3 || m.cols < 3 || crate::dotprodsimp_state() == Some(false) {
            return Ok(None);
        }
        let Some(dm) = self.exact_symbolic_dm_over(m, true) else {
            return Ok(None);
        };
        let (numerator, denominator, pivots) =
            bela_polys::matrices::rref::rref_den(&dm.to_rep(), "FF", true).map_err(dm_err)?;
        // Over the Gaussian rationals only a reduced form of zeros and ones
        // has no expression-form choice (full column rank, as for an
        // invertible matrix); other entries keep the expression algorithm.
        if is_gaussian_ground(&dm.dom) {
            let free_entries = (0..pivots.len()).any(|i| {
                (0..m.cols).any(|j| !pivots.contains(&j) && !numerator.getitem(i, j).is_zero())
            });
            if free_entries {
                return Ok(None);
            }
            let mut reduced = Matrix::new(m.rows, m.cols, vec![self.zero(); m.rows * m.cols]);
            for (i, &j) in pivots.iter().enumerate() {
                reduced.data[i * m.cols + j] = self.one();
            }
            return Ok(Some((reduced, pivots)));
        }
        let normalized = numerator
            .convert_to(&dm.dom.get_field())
            .map_err(dm_err)?
            .div_scalar(&denominator, &dm.dom)
            .map_err(dm_err)?;
        let mut reduced = self.rep_to_matrix(&normalized);
        for entry in &mut reduced.data {
            *entry = self.dotprodsimp(entry);
        }
        Ok(Some((reduced, pivots)))
    }
    fn matrix_nullspace_polynomial(&self, m: &Matrix) -> MResult<Option<Vec<Matrix>>> {
        Ok(self
            .matrix_rref_polynomial(m)?
            .map(|(r, p)| self.matrix_nullspace_from_rref(&r, &p)))
    }
    fn matrix_rank_polynomial(&self, m: &Matrix) -> MResult<Option<usize>> {
        Ok(self.polynomial_pivots(m)?.map(|pivots| pivots.len()))
    }
    fn matrix_inverse_ge_polynomial(&self, m: &Matrix) -> MResult<Option<Matrix>> {
        if m.rows < 3 || !m.is_square() || crate::dotprodsimp_state() == Some(false) {
            return Ok(None);
        }
        let Some(dm) = self.exact_symbolic_dm(m) else {
            return Ok(None);
        };
        // The polynomial-ring solve uses the same augmented Gauss–Jordan
        // elimination, but divides each row update by the previous pivot
        // exactly instead of retaining the growing expression factors.
        if !matches!(dm.dom, Dom::Poly(_)) {
            return Ok(None);
        }
        self.matrix_inv_dm(&dm).map(Some)
    }
    fn matrix_columnspace_polynomial(&self, m: &Matrix) -> MResult<Option<Vec<Matrix>>> {
        Ok(self.polynomial_pivots(m)?.map(|pivots| {
            pivots
                .into_iter()
                .map(|j| Matrix::new(m.rows, 1, m.col(j)))
                .collect()
        }))
    }
}

/// A ground of the Gaussian integers or rationals, possibly under a
/// polynomial ring or fraction field.
fn is_gaussian_ground(dom: &Dom) -> bool {
    match dom {
        Dom::Poly(r) | Dom::Frac(r) => r.dom.is_gaussian(),
        d => d.is_gaussian(),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DmSymbolicContextInternal {
    fn exact_symbolic_dm(&self, m: &Matrix) -> Option<DM>;
    /// [`Self::exact_symbolic_dm`], also over `ZZ_I` and `QQ_I` when
    /// `gaussian`: zero tests are as exact there, but conversion back to
    /// expressions gives other forms.
    fn exact_symbolic_dm_over(&self, m: &Matrix, gaussian: bool) -> Option<DM>;
    /// The pivot columns of fraction-free elimination over the exact
    /// symbolic domain (Gaussian grounds included), for at least 3x3
    /// matrices.
    fn polynomial_pivots(&self, m: &Matrix) -> MResult<Option<Vec<usize>>>;
}

impl DmSymbolicContextInternal for crate::Context {
    fn exact_symbolic_dm(&self, m: &Matrix) -> Option<DM> {
        self.exact_symbolic_dm_over(m, false)
    }
    fn polynomial_pivots(&self, m: &Matrix) -> MResult<Option<Vec<usize>>> {
        if m.rows < 3 || m.cols < 3 {
            return Ok(None);
        }
        let Some(dm) = self.exact_symbolic_dm_over(m, true) else {
            return Ok(None);
        };
        let (_, _, pivots) =
            bela_polys::matrices::rref::rref_den(&dm.to_rep(), "FF", true).map_err(dm_err)?;
        Ok(Some(pivots))
    }
    fn exact_symbolic_dm_over(&self, m: &Matrix, gaussian: bool) -> Option<DM> {
        if m.data.iter().all(|e| matches!(e.node(), Node::Number(_))) {
            return None;
        }
        // This is an optional optimization: inference outside the supported
        // class retains the expression algorithm, including its exceptions.
        let dm = self.matrix_to_dm(m).ok()??;
        let r = match &dm.dom {
            Dom::Poly(r) | Dom::Frac(r)
                if matches!(r.dom, Dom::ZZ | Dom::QQ)
                    || (gaussian && matches!(r.dom, Dom::ZZ_I | Dom::QQ_I)) =>
            {
                r
            }
            _ => return None,
        };
        if r.symbols.iter().any(|g| {
            let e = gen_expr(g);
            !matches!(e.node(), Node::Symbol(_))
                || e.maybe_nc()
                || self.is_zero_fact(&e) == Some(true)
                || crate::assume::facts(&e).finite() == Some(false)
        }) {
            return None;
        }
        Some(dm)
    }
}
