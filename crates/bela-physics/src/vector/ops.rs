//! Vector arithmetic: `Vector.__init__`'s merge, sums, scalar products,
//! `dot`, `cross`, `express` and `to_matrix`, each in the order of
//! SymPy's methods (so the same expressions are built).
use super::{Built, Frames, Term, Terms};
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr, Node};
use bela_core::matrix_node as immutable;
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::class;
use bela_matrices::expressions::ops;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// The unit column of axis `i`.
fn unit(c: &Context, i: usize) -> Vec<Expr> {
    (0..3).map(|j| c.integer(i64::from(i == j))).collect()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait VectorOpsContext {
    /// `Vector(terms)`: the columns of a frame summed (in the order of the
    /// frames' first terms; a summed column is `fresh`), and zero columns
    /// dropped.
    fn pv_build<R: Frames>(
        &self,
        fr: &mut R,
        terms: Vec<Term<R::Frame>>,
    ) -> Result<Built<R::Frame>, R::Err>;
    /// `scalar * column` as the scalar's `__mul__` computes it (the
    /// explicit matrix product); `None` when that is not an
    /// `ImmutableDenseMatrix` column (or the scalar is a matrix or a
    /// Python object).
    fn pv_scale_column(&self, s: &Expr, col: Vec<Expr>) -> crate::Result<Option<Vec<Expr>>>;
    /// `Vector.__mul__`: every column times `s`, then `Vector(terms)`.
    fn pv_scale<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        s: &Expr,
    ) -> Result<Option<Terms<R::Frame>>, R::Err>;
    /// `Vector.dot`: the sum (from 0, in order) over the terms `a` of `v`
    /// and `b` of `w` of `(b.T * b.frame.dcm(a.frame) * a)[0]`.
    fn pv_dot<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        w: &[Term<R::Frame>],
    ) -> Result<Expr, R::Err>;
    /// `Vector.cross`: for each term of `w` (in its frame `F`), the
    /// determinant of `F`'s axes, `v`'s components and the term's,
    /// `F.x*(a1*b2 - a2*b1) + F.y*(...) + F.z*(...)`; the parts' terms
    /// collected into one Vector. `None` where SymPy's scalar product is
    /// not a plain column.
    fn pv_cross<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        w: &[Term<R::Frame>],
    ) -> Result<Option<Terms<R::Frame>>, R::Err>;
    /// `express(v, frame)` (without `variables`): each term's column
    /// rotated into `frame` (`frame.dcm(F) * column`), the terms summed
    /// in order. `None` when a DCM or a product is not an
    /// `ImmutableDenseMatrix`.
    fn pv_express<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        frame: &R::Frame,
    ) -> Result<Option<Terms<R::Frame>>, R::Err>;
    /// `Vector.to_matrix(frame)`: the components along `frame`'s axes, as
    /// an `ImmutableDenseMatrix` column.
    fn pv_to_matrix<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        frame: &R::Frame,
    ) -> Result<Expr, R::Err>;
}

impl VectorOpsContext for crate::Context {
    fn pv_build<R: Frames>(
        &self,
        fr: &mut R,
        terms: Vec<Term<R::Frame>>,
    ) -> Result<Built<R::Frame>, R::Err> {
        let mut merged: Vec<(Term<R::Frame>, bool)> = Vec::with_capacity(terms.len());
        for t in terms {
            if let Some((old, fresh)) = merged.iter_mut().find(|(o, _)| fr.same(&o.frame, &t.frame))
            {
                let sum = self.matrix_add(
                    &Matrix::new(3, 1, std::mem::take(&mut old.col)),
                    &Matrix::new(3, 1, t.col),
                );
                old.col = sum.data;
                *fresh = true;
            } else {
                merged.push((t, false));
            }
        }
        let mut out = Vec::with_capacity(merged.len());
        'terms: for (t, fresh) in merged {
            for e in &t.col {
                if !fr.is_zero(e)? {
                    out.push((t, fresh));
                    continue 'terms;
                }
            }
        }
        Ok(out)
    }
    fn pv_scale_column(&self, s: &Expr, col: Vec<Expr>) -> crate::Result<Option<Vec<Expr>>> {
        if matches!(s.node(), Node::Opaque(..)) || bela_matrices::is_matrix(s) {
            return Ok(None);
        }
        let mat = immutable::new(self, 3, 1, col)?;
        let Some(r) = ops::binary(ops::Op::Mul, s, &mat)? else {
            return Ok(None);
        };
        if class(&r) != Some(MatClass::ImmutableDenseMatrix) {
            return Ok(None);
        }
        let m = immutable::to_matrix(&r)?;
        Ok((m.rows == 3 && m.cols == 1).then_some(m.data))
    }
    fn pv_scale<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        s: &Expr,
    ) -> Result<Option<Terms<R::Frame>>, R::Err> {
        let mut out = Vec::with_capacity(v.len());
        for t in v {
            let Some(col) = self.pv_scale_column(s, t.col.clone())? else {
                return Ok(None);
            };
            out.push(Term {
                col,
                frame: t.frame.clone(),
            });
        }
        self.pv_build_terms(fr, out).map(Some)
    }
    fn pv_dot<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        w: &[Term<R::Frame>],
    ) -> Result<Expr, R::Err> {
        let mut out = self.zero();
        for a in v {
            for b in w {
                let (dcm, _) = fr.dcm(&b.frame, &a.frame)?;
                let bt = Matrix::new(1, 3, b.col.clone());
                let left = self.matrix_multiply(&bt, &Matrix::new(3, 3, dcm), None);
                let m = self.matrix_multiply(&left, &Matrix::new(3, 1, a.col.clone()), None);
                out = self.py_add(&out, &m.data[0])?;
            }
        }
        Ok(out)
    }
    fn pv_cross<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        w: &[Term<R::Frame>],
    ) -> Result<Option<Terms<R::Frame>>, R::Err> {
        let mut out = Vec::new();
        for t in w {
            let rhs = self.pv_build_terms(fr, vec![t.clone()])?;
            let a = self.pv_components(fr, v, &t.frame)?;
            let b = self.pv_components(fr, &rhs, &t.frame)?;
            let det = |i: usize, j: usize| -> crate::Result<Expr> {
                self.py_sub(&self.py_mul(&a[i], &b[j])?, &self.py_mul(&a[j], &b[i])?)
            };
            let scalars = [det(1, 2)?, det(2, 0)?, det(0, 1)?];
            let mut partial: Vec<Term<R::Frame>> = Vec::new();
            for (i, s) in scalars.iter().enumerate() {
                let axis = [Term {
                    col: unit(self, i),
                    frame: t.frame.clone(),
                }];
                let Some(part) = self.pv_scale(fr, &axis, s)? else {
                    return Ok(None);
                };
                partial = if i == 0 {
                    part
                } else if part.is_empty() {
                    partial
                } else {
                    partial.extend(part);
                    self.pv_build_terms(fr, partial)?
                };
            }
            out.extend(partial);
        }
        self.pv_build_terms(fr, out).map(Some)
    }
    fn pv_express<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        frame: &R::Frame,
    ) -> Result<Option<Terms<R::Frame>>, R::Err> {
        let mut out: Vec<Term<R::Frame>> = Vec::new();
        for t in v {
            let term = if fr.same(&t.frame, frame) {
                t.clone()
            } else {
                let (dcm, imm) = fr.dcm(frame, &t.frame)?;
                if !imm {
                    return Ok(None);
                }
                let dcm = immutable::new(self, 3, 3, dcm)?;
                let col = immutable::new(self, 3, 1, t.col.clone())?;
                let Some(r) = ops::binary(ops::Op::Mul, &dcm, &col)? else {
                    return Ok(None);
                };
                if class(&r) != Some(MatClass::ImmutableDenseMatrix) {
                    return Ok(None);
                }
                let m = immutable::to_matrix(&r)?;
                if m.rows != 3 || m.cols != 1 {
                    return Ok(None);
                }
                Term {
                    col: m.data,
                    frame: frame.clone(),
                }
            };
            let part = self.pv_build_terms(fr, vec![term])?;
            if !part.is_empty() {
                out.extend(part);
                out = self.pv_build_terms(fr, out)?;
            }
        }
        Ok(Some(out))
    }
    fn pv_to_matrix<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        frame: &R::Frame,
    ) -> Result<Expr, R::Err> {
        let entries = self.pv_components(fr, v, frame)?;
        Ok(immutable::new(self, 3, 1, entries)?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait VectorOpsContextInternal {
    /// [`Context::pv_build`] keeping only the terms.
    fn pv_build_terms<R: Frames>(
        &self,
        fr: &mut R,
        terms: Vec<Term<R::Frame>>,
    ) -> Result<Vec<Term<R::Frame>>, R::Err>;
    /// `v.dot(frame.x)` and its siblings: the components of `v` along the
    /// axes of `frame`.
    fn pv_components<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        frame: &R::Frame,
    ) -> Result<Vec<Expr>, R::Err>;
}

impl VectorOpsContextInternal for crate::Context {
    fn pv_build_terms<R: Frames>(
        &self,
        fr: &mut R,
        terms: Vec<Term<R::Frame>>,
    ) -> Result<Vec<Term<R::Frame>>, R::Err> {
        Ok(self
            .pv_build(fr, terms)?
            .into_iter()
            .map(|(t, _)| t)
            .collect())
    }
    fn pv_components<R: Frames>(
        &self,
        fr: &mut R,
        v: &[Term<R::Frame>],
        frame: &R::Frame,
    ) -> Result<Vec<Expr>, R::Err> {
        (0..3)
            .map(|i| {
                let axis = [Term {
                    col: unit(self, i),
                    frame: frame.clone(),
                }];
                self.pv_dot(fr, v, &axis)
            })
            .collect()
    }
}
