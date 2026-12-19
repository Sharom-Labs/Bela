//! Mutable explicit storage and representation lifecycle shared by adapters.
use super::{EntryLayout, Matrix, MatrixError, StoredIterator, StoredRepresentation};
use crate::Expr;
use std::sync::{Arc, Mutex};

#[derive(Debug)]
pub struct MatrixStorage {
    pub matrix: Matrix,
    pub layout: EntryLayout,
    pub representation: Option<Arc<Mutex<StoredRepresentation>>>,
}
impl std::ops::Deref for MatrixStorage {
    type Target = Matrix;
    fn deref(&self) -> &Matrix {
        &self.matrix
    }
}
impl MatrixStorage {
    pub fn new(matrix: Matrix, mutable: bool) -> Self {
        let layout = EntryLayout::new(&matrix);
        Self::with_layout(matrix, layout, mutable)
    }
    pub fn with_layout(matrix: Matrix, layout: EntryLayout, mutable: bool) -> Self {
        let representation =
            mutable.then(|| Arc::new(Mutex::new(StoredRepresentation::new(&matrix, &layout))));
        Self {
            matrix,
            layout,
            representation,
        }
    }
    pub fn refresh_representation(&mut self) {
        if self.representation.is_some() {
            self.representation = Some(Arc::new(Mutex::new(StoredRepresentation::new(
                &self.matrix,
                &self.layout,
            ))));
        }
    }
    /// Scalar assignment unifies the representation domain before its final
    /// storage bounds check. A failing write can therefore detach old views.
    pub fn unify_assignment_domain(&mut self, value: &Expr) {
        let domain = self.layout.domain.max(super::EntryDomain::of(value));
        if domain != self.layout.domain {
            self.layout.domain = domain;
            self.refresh_representation();
        }
    }
    pub fn set(&mut self, i: usize, j: usize, value: Expr) {
        self.set_with_truth(i, j, value, false);
    }
    /// A host's non-Expr truth probe is transport metadata; domain conversion
    /// precedes canonicalization even when the assigned object is false.
    pub fn set_with_truth(&mut self, i: usize, j: usize, value: Expr, falsy: bool) {
        let assigned = super::EntryDomain::of(&value);
        let image = if falsy { value.context().zero() } else { value };
        self.set_classified(i, j, image, assigned);
    }
    fn set_classified(&mut self, i: usize, j: usize, image: Expr, assigned: super::EntryDomain) {
        let domain = self.layout.domain;
        self.layout.set(&mut self.matrix, i, j, image);
        self.layout.domain = self.layout.domain.max(assigned);
        if domain != self.layout.domain {
            self.refresh_representation();
        } else if let Some(rep) = &self.representation {
            rep.lock()
                .expect("native representation mutation does not run host code")
                .set_typed(
                    i,
                    j,
                    self.matrix.get(i, j).clone(),
                    self.layout.key_kind(i, j),
                );
        }
    }
    pub fn set_flat(&mut self, k: usize, value: Expr) -> Result<(), MatrixError> {
        if k >= self.matrix.data.len() {
            return Err(MatrixError::Index("matrix index out of range".into()));
        }
        self.set(k / self.matrix.cols, k % self.matrix.cols, value);
        Ok(())
    }
    pub fn fill(&mut self, value: Expr) {
        self.layout.fill(&mut self.matrix, value);
        self.refresh_representation();
    }
    pub fn delete(&mut self, i: usize, row: bool) -> Result<(), MatrixError> {
        let result = if row {
            self.matrix.without_row(i as i64)?
        } else {
            self.matrix.without_col(i as i64)?
        };
        self.layout.delete(i, row);
        self.matrix = result;
        self.refresh_representation();
        Ok(())
    }
    pub fn swap(&mut self, i: usize, j: usize, row: bool) {
        let count = if row {
            self.matrix.cols
        } else {
            self.matrix.rows
        };
        for k in 0..count {
            let (a, b) = if row {
                ((i, k), (j, k))
            } else {
                ((k, i), (k, j))
            };
            let left = self.matrix.get(a.0, a.1).clone();
            let right = self.matrix.get(b.0, b.1).clone();
            self.set(a.0, a.1, right);
            self.set(b.0, b.1, left);
        }
    }
    pub fn swap_checked(&mut self, i: usize, j: usize, row: bool) -> Result<(), MatrixError> {
        let size = if row {
            self.matrix.rows
        } else {
            self.matrix.cols
        };
        if i >= size || j >= size {
            return Err(MatrixError::Index(
                if row {
                    "row index out of range"
                } else {
                    "column index out of range"
                }
                .into(),
            ));
        }
        self.swap(i, j, row);
        Ok(())
    }
    pub fn copied(&self) -> Self {
        Self {
            matrix: self.matrix.clone(),
            layout: self.layout.clone(),
            representation: self.representation.as_ref().map(|rep| {
                Arc::new(Mutex::new(
                    rep.lock()
                        .expect("native representation copying does not run host code")
                        .copied(),
                ))
            }),
        }
    }
    /// Sparse constructor conversion keeps stored order but infers a fresh domain.
    pub fn reclassified(&self) -> Self {
        let mut layout = self.layout.clone();
        layout.domain = EntryLayout::new(&self.matrix).domain;
        Self::with_layout(self.matrix.clone(), layout, self.representation.is_some())
    }
    pub fn transposed(&self) -> Self {
        Self::with_layout(
            self.matrix.transpose(),
            self.layout.transpose(),
            self.representation.is_some(),
        )
    }
    pub fn iterator(&self) -> StoredIterator {
        let rep = self.representation.clone().unwrap_or_else(|| {
            Arc::new(Mutex::new(StoredRepresentation::new(
                &self.matrix,
                &self.layout,
            )))
        });
        StoredIterator::new(rep)
    }
}
