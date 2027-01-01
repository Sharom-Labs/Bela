//! Determinants, from `sympy/matrices/determinant.py` and
//! `LUdecomposition_Simple` in `sympy/matrices/decompositions.py`.
//!
//! Ported from SymPy 1.14. Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError};
use crate::expr::Expr;
pub use crate::matrix_data::{DetMethod, ZeroTest};
use crate::number::Number;

/// A pivot found by `_find_reasonable_pivot`: its offset and value, and
/// the entries the search determined (offset, new value).
pub struct Pivot {
    pub offset: Option<usize>,
    pub value: Option<Expr>,
    pub newly_determined: Vec<(usize, Expr)>,
    /// Whether the pivot is only assumed to be nonzero.
    pub assumed: bool,
    /// Whether it can't be told if the pivot is zero: nobody may divide by it.
    pub undecided: bool,
}

const RANK_MSG: &str = "Rank of matrix is strictly less than number of rows or columns. Pass keyword argument rankcheck=False to compute the LU decomposition of this matrix.";

#[cfg(test)]
#[path = "det/lu_callback_tests.rs"]
mod lu_callback_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DetContext {
    fn zero_test(&self, t: ZeroTest, e: &Expr) -> Option<bool>;
    /// `_find_reasonable_pivot_naive(col, iszerofunc, simpfunc)`: the
    /// first entry known to be nonzero, else the first undecided one
    /// (assumed nonzero), trying `simpfunc` (`simplify`) on the undecided
    /// ones first.
    fn find_reasonable_pivot_naive_with<P: super::EliminationPolicy>(
        &self,
        col: &[Expr],
        policy: &mut P,
        simplify: bool,
    ) -> Result<Pivot, P::Error>;
    /// `_find_reasonable_pivot(col, iszerofunc, simpfunc=_simplify)`.
    fn find_reasonable_pivot(&self, col: &[Expr], t: ZeroTest) -> Pivot;
    fn find_pivot_with<P: super::EliminationPolicy>(
        &self,
        col: &[Expr],
        policy: &mut P,
    ) -> Result<Pivot, P::Error>;
    /// `M.det(method)`.
    fn matrix_det(&self, m: &Matrix, method: DetMethod) -> MResult<Expr>;
    /// `M._eval_det_<method>()`: the method itself, without `det`'s
    /// small cases and block decomposition.
    fn matrix_det_method(&self, m: &Matrix, method: DetMethod) -> MResult<Expr>;
    /// `LUdecomposition_Simple(iszerofunc=_iszero, simpfunc=None)`: the
    /// combined LU matrix and the number of row swaps.
    fn lu_decomposition_simple(
        &self,
        m: &Matrix,
        rankcheck: bool,
    ) -> MResult<(Matrix, Vec<(usize, usize)>)>;
    /// LU with a fallible, tri-state zero predicate. Port of SymPy 1.14
    /// `_LUdecomposition_Simple` and `_find_reasonable_pivot_naive`.
    /// Only `None` is indeterminate; a known nonzero beats an earlier unknown.
    /// The predicate's boolean argument selects truth testing (rank checks)
    /// rather than tri-state classification (pivot search). This lets language
    /// bindings defer truth conversion, including its errors, until required.
    fn lu_decomposition_with_zero<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rankcheck: bool,
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
    ) -> Result<(Matrix, Vec<(usize, usize)>), E>;
    /// `M.LUsolve(rhs)`: solve `M*x = rhs` with `LUdecomposition_Simple`.
    fn matrix_lu_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// LU solve sharing the same fallible zero predicate for pivoting,
    /// rank checking and overdetermined-system consistency. The error mapper
    /// applies only during decomposition: SymPy's Python wrapper translates
    /// ValueError there, but not during the consistency check.
    fn matrix_lu_solve_with_zero<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rhs: &Matrix,
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
        decomposition_error: impl FnOnce(E) -> E,
    ) -> Result<Matrix, E>;
    /// `M.inverse_LU()`: `LUsolve` with the identity, checking the
    /// determinant first when there are symbols.
    fn matrix_inverse_lu(&self, m: &Matrix) -> MResult<Matrix>;
    /// `_verify_invertible`: the Berkowitz determinant, which must not be
    /// zero.
    fn verify_invertible(&self, m: &Matrix) -> MResult<Expr>;
    /// Public determinant dispatch preserves small-matrix and SCC shortcuts.
    fn matrix_det_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        method: DetMethod,
        p: &mut P,
    ) -> Result<Expr, P::Error>;
    fn matrix_det_method_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        method: DetMethod,
        p: &mut P,
        lu_simplify: bool,
    ) -> Result<Expr, P::Error>;
    fn verify_invertible_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        p: &mut P,
    ) -> Result<Expr, P::Error>;
    fn matrix_inverse_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        method: &str,
        p: &mut P,
    ) -> Result<Matrix, P::Error>;
    /// `M.inverse_BLOCK()` (`_inv_block`): by LU up to 20 rows, else from
    /// the inverses of the lower right block and its Schur complement
    /// (LU again when one of them is singular).
    fn matrix_inverse_block(&self, m: &Matrix) -> MResult<Matrix>;
    /// `M.minor_submatrix(i, j).det(method)` with SymPy's sign: the
    /// cofactor `(-1)**(i + j) * minor`.
    fn matrix_cofactor(&self, m: &Matrix, i: usize, j: usize, method: DetMethod) -> MResult<Expr>;
    /// `M.adjugate(method)`: the transposed cofactor matrix.
    fn matrix_adjugate(&self, m: &Matrix, method: DetMethod) -> MResult<Matrix>;
}

impl DetContext for crate::Context {
    fn zero_test(&self, t: ZeroTest, e: &Expr) -> Option<bool> {
        match t {
            ZeroTest::IsZero => self.is_zero_fact(e),
            ZeroTest::ExpandMul if self.is_zero_after_expand_mul(e) => Some(true),
            // The expansion proves only zeros.
            ZeroTest::ExpandMul => self.vanishes(e).unwrap_or(None),
        }
    }
    fn find_reasonable_pivot_naive_with<P: super::EliminationPolicy>(
        &self,
        col: &[Expr],
        policy: &mut P,
        simplify: bool,
    ) -> Result<Pivot, P::Error> {
        let pivot = |i: usize, value: Expr, nd, assumed| Pivot {
            offset: Some(i),
            value: Some(value),
            newly_determined: nd,
            assumed,
            undecided: assumed,
        };
        let mut indeterminates = vec![];
        for (i, v) in col.iter().enumerate() {
            let z = policy.test(v)?;
            if policy.eq(&z, false)? {
                return Ok(pivot(i, v.clone(), vec![], false));
            } else if policy.eq_none(&z)? {
                indeterminates.push((i, v.clone()));
            }
        }
        let Some((i0, v0)) = indeterminates.first().cloned() else {
            return Ok(Pivot {
                offset: None,
                value: None,
                newly_determined: vec![],
                assumed: false,
                undecided: false,
            });
        };
        if !simplify {
            return Ok(pivot(i0, v0, vec![], true));
        }
        let mut newly_determined = vec![];
        for (i, v) in indeterminates {
            let (t, changed) = policy.simplify_changed(&v)?;
            if changed {
                newly_determined.push((i, t.clone()));
                let z = policy.test(&t)?;
                if policy.eq(&z, false)? {
                    return Ok(pivot(i, t, newly_determined, false));
                }
            }
        }
        Ok(pivot(i0, v0, newly_determined, true))
    }
    fn find_reasonable_pivot(&self, col: &[Expr], t: ZeroTest) -> Pivot {
        self.find_pivot_with(
            col,
            &mut super::NativeElimination {
                context: self,
                zero: t,
            },
        )
        .expect("native pivot policy")
    }
    fn find_pivot_with<P: super::EliminationPolicy>(
        &self,
        col: &[Expr],
        policy: &mut P,
    ) -> Result<Pivot, P::Error> {
        let none = |nd| Pivot {
            offset: None,
            value: None,
            newly_determined: nd,
            assumed: false,
            undecided: false,
        };
        let found = |i: usize, value: Expr, nd, assumed| Pivot {
            offset: Some(i),
            value: Some(value),
            newly_determined: nd,
            assumed,
            undecided: false,
        };
        if col
            .iter()
            .all(|x| matches!(x.as_number(), Some(Number::Integer(_) | Number::Float(_))))
            && col
                .iter()
                .any(|x| matches!(x.as_number(), Some(Number::Float(_))))
        {
            let abs: Vec<_> = col
                .iter()
                .map(|x| {
                    if super::falsy(x) {
                        self.zero()
                    } else {
                        self.number_abs(x)
                    }
                })
                .collect();
            // Python max retains the FIRST equal value. Iterator::max_by
            // retains the last, which changes pivots and callback precision
            // when equal floats carry different precisions (or mix with ints).
            let mut best = 0;
            for i in 1..abs.len() {
                if abs[i]
                    .as_number()
                    .unwrap()
                    .cmp_value(abs[best].as_number().unwrap())
                    == std::cmp::Ordering::Greater
                {
                    best = i;
                }
            }
            let v = policy.test(&abs[best])?;
            if policy.truth(&v)? {
                let nd = if !abs[best].is_zero() {
                    col.iter()
                        .enumerate()
                        .filter(|(_, x)| !x.is_zero())
                        .map(|(i, _)| (i, self.zero()))
                        .collect()
                } else {
                    vec![]
                };
                return Ok(none(nd));
            }
            let i = abs.iter().position(|x| x == &abs[best]).unwrap();
            return Ok(found(i, col[i].clone(), vec![], false));
        }
        let mut possible = vec![];
        for (i, x) in col.iter().enumerate() {
            let v = policy.test(x)?;
            if policy.eq(&v, false)? {
                return Ok(found(i, x.clone(), vec![], false));
            }
            possible.push(v);
        }
        let all = |values: &[P::Value], p: &P| -> Result<bool, P::Error> {
            for v in values {
                if !p.truth(v)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        if all(&possible, policy)? {
            return Ok(none(vec![]));
        }
        let mut nd = vec![];
        for (i, x) in col.iter().enumerate() {
            if !policy.unknown(&possible[i]) {
                continue;
            }
            let simplified = policy.simplify(x)?;
            let v = policy.test(&simplified)?;
            if policy.known(&v)? {
                nd.push((i, simplified.clone()));
            }
            if policy.eq(&v, false)? {
                return Ok(found(i, simplified, nd, false));
            }
            possible[i] = v;
        }
        if all(&possible, policy)? {
            return Ok(none(nd));
        }
        let mut proven = vec![false; col.len()];
        let mut nonzero = None;
        for (i, x) in col.iter().enumerate() {
            if !policy.unknown(&possible[i]) {
                continue;
            }
            match self.elimination_equals_zero(x).map_err(P::Error::from)? {
                Some(true) => {
                    proven[i] = true;
                    nd.push((i, self.zero()));
                }
                Some(false) if nonzero.is_none() => nonzero = Some(i),
                _ => {}
            }
        }
        let mut all_zero = true;
        for (i, v) in possible.iter().enumerate() {
            if !proven[i] && !policy.truth(v)? {
                all_zero = false;
                break;
            }
        }
        if all_zero {
            return Ok(none(nd));
        }
        if let Some(i) = nonzero {
            return Ok(found(i, col[i].clone(), nd, true));
        }
        let mut open = None;
        let mut skipped = false;
        for (i, v) in possible.iter().enumerate() {
            if proven[i] || !policy.eq_none(v)? {
                continue;
            }
            // This may be an answer that equals None without being it.
            match self
                .elimination_equals_zero(&col[i])
                .map_err(P::Error::from)?
            {
                Some(false) => return Ok(found(i, col[i].clone(), nd, true)),
                Some(true) => {
                    skipped = true;
                    nd.push((i, self.zero()));
                }
                None if open.is_none() => open = Some(i),
                None => {}
            }
        }
        if let Some(i) = open {
            let mut pivot = found(i, col[i].clone(), nd, true);
            pivot.undecided = true;
            return Ok(pivot);
        }
        if skipped {
            return Ok(none(nd));
        }
        // `possible.index(None)`, worded for the followed Python by the binding.
        Err(super::MatrixError::Value("None is not in list".into()).into())
    }
    fn matrix_det(&self, m: &Matrix, method: DetMethod) -> MResult<Expr> {
        if let Some((_, _, sign)) = bela_core::matrix_data::orthogonal_projection(m) {
            return Ok(self.int(i64::from(sign)));
        }
        crate::install();
        if method == DetMethod::Bareiss
            && let Some(det) = self.matrix_det_polynomial(m)?
        {
            return Ok(det);
        }
        let n = m.rows;
        if n == m.cols {
            match n {
                0 => return Ok(self.one()),
                1 => return Ok(m.get(0, 0).clone()),
                2 => {
                    let d = self.op_sub(
                        &self.op_mul(m.get(0, 0), m.get(1, 1)),
                        &self.op_mul(m.get(0, 1), m.get(1, 0)),
                    );
                    return Ok(self.isimp_on(&d));
                }
                3 => {
                    let p = |a: (usize, usize), b: (usize, usize), c: (usize, usize)| {
                        self.op_mul(
                            &self.op_mul(m.get(a.0, a.1), m.get(b.0, b.1)),
                            m.get(c.0, c.1),
                        )
                    };
                    let mut d = p((0, 0), (1, 1), (2, 2));
                    d = self.op_add(&d, &p((0, 1), (1, 2), (2, 0)));
                    d = self.op_add(&d, &p((0, 2), (1, 0), (2, 1)));
                    d = self.op_sub(&d, &p((0, 2), (1, 1), (2, 0)));
                    d = self.op_sub(&d, &p((0, 0), (1, 2), (2, 1)));
                    d = self.op_sub(&d, &p((0, 1), (1, 0), (2, 2)));
                    return Ok(self.isimp_on(&d));
                }
                _ => {}
            }
        }
        let mut dets = vec![];
        for b in self.matrix_scc(m)? {
            let block = m.extract(&b, &b);
            dets.push(match method {
                DetMethod::DomainGE => self.matrix_det_domain(&block)?,
                _ => self.matrix_det_method(&block, method)?,
            });
        }
        Ok(self.mul_(dets))
    }
    fn matrix_det_method(&self, m: &Matrix, method: DetMethod) -> MResult<Expr> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        match method {
            DetMethod::DomainGE => self.matrix_det_domain(m),
            DetMethod::Bareiss | DetMethod::LU => self.matrix_det_method_with(
                m,
                method,
                &mut super::NativeElimination {
                    context: self,
                    zero: if method == DetMethod::Bareiss {
                        ZeroTest::ExpandMul
                    } else {
                        ZeroTest::IsZero
                    },
                },
                false,
            ),
            _ => Ok(self.det_block(m, method)),
        }
    }
    fn lu_decomposition_simple(
        &self,
        m: &Matrix,
        rankcheck: bool,
    ) -> MResult<(Matrix, Vec<(usize, usize)>)> {
        self.lu_decomposition_with_zero(m, rankcheck, &mut |e, _| Ok(self.vanishes(e)?))
    }
    fn lu_decomposition_with_zero<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rankcheck: bool,
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
    ) -> Result<(Matrix, Vec<(usize, usize)>), E> {
        self.lu_with_zero(m, rankcheck, zero, false)
    }
    fn matrix_lu_solve(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        self.matrix_lu_solve_with_zero(m, rhs, &mut |e, _| Ok(self.vanishes(e)?), |e| e)
    }
    fn matrix_lu_solve_with_zero<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rhs: &Matrix,
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
        decomposition_error: impl FnOnce(E) -> E,
    ) -> Result<Matrix, E> {
        if rhs.rows != m.rows {
            return Err(MatrixError::Shape(
                "``M`` and ``rhs`` must have the same number of rows.".into(),
            )
            .into());
        }
        let (rows, n) = (m.rows, m.cols);
        if rows < n {
            return Err(MatrixError::NotImplemented(
                "Underdetermined systems not supported.".into(),
            )
            .into());
        }
        let (a, perm) = self
            .lu_with_zero(m, true, zero, true)
            .map_err(decomposition_error)?;
        // `rhs.permute_rows(perm)`: the swaps (reversed for 'forward')
        // composed as cycles, left to right.
        let mut mapping: Vec<usize> = (0..=rhs.rows).collect();
        for &(i, j) in perm.iter().rev() {
            if i != j {
                for v in &mut mapping {
                    if *v == i {
                        *v = j;
                    } else if *v == j {
                        *v = i;
                    }
                }
            }
        }
        let mut b = Matrix::from_fn(rhs.rows, rhs.cols, |i, j| {
            Ok(rhs.get(mapping[i], j).clone())
        })?;
        let zip_row_op = |b: &mut Matrix, i: usize, j: usize, scale: &Expr| {
            for c in 0..b.cols {
                let v = self.op_sub(b.get(i, c), &self.op_mul(scale, b.get(j, c)));
                b.setitem(self, i, c, self.isimp_off(&v));
            }
        };
        for i in 0..rows {
            for j in 0..i.min(n) {
                let scale = a.get(i, j).clone();
                zip_row_op(&mut b, i, j, &scale);
            }
        }
        if rows > n {
            for i in n..rows {
                for j in 0..b.cols {
                    let left = b.get(i, j);
                    if zero(left, true)? != Some(true) && !self.vanishing_divisor(left)? {
                        return Err(MatrixError::Value("The system is inconsistent.".into()).into());
                    }
                }
            }
            b = b.slice(0..n, 0..b.cols);
        }
        for i in (0..n).rev() {
            for j in i + 1..n {
                let scale = a.get(i, j).clone();
                zip_row_op(&mut b, i, j, &scale);
            }
            let inv = self.pow_(a.get(i, i), &self.int(-1));
            for c in 0..b.cols {
                let v = self.op_mul(&inv, b.get(i, c));
                b.setitem(self, i, c, self.isimp_off(&v));
            }
        }
        Ok(b)
    }
    fn matrix_inverse_lu(&self, m: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "A Matrix must be square to invert.".into(),
            ));
        }
        if m.data.iter().any(|e| !self.free_symbols(e).is_empty()) {
            self.verify_invertible(m)?;
        }
        self.matrix_lu_solve(m, &Matrix::eye(self, m.rows))
    }
    fn verify_invertible(&self, m: &Matrix) -> MResult<Expr> {
        self.verify_invertible_with(
            m,
            &mut super::NativeElimination {
                context: self,
                zero: ZeroTest::IsZero,
            },
        )
    }
    fn matrix_det_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        method: DetMethod,
        p: &mut P,
    ) -> Result<Expr, P::Error> {
        if m.is_square() && m.rows <= 3 {
            return self.matrix_det(m, method).map_err(P::Error::from);
        }
        let mut ds = vec![];
        for b in self.matrix_scc(m).map_err(P::Error::from)? {
            ds.push(self.matrix_det_method_with(&m.extract(&b, &b), method, p, false)?);
        }
        Ok(self.mul_(ds))
    }
    fn matrix_det_method_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        method: DetMethod,
        p: &mut P,
        lu_simplify: bool,
    ) -> Result<Expr, P::Error> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()).into());
        }
        match method {
            // Without a pivot that is known not to be zero, a method without
            // divisions.
            DetMethod::Bareiss => Ok(self
                .bareiss_with(m, &self.one(), p)?
                .unwrap_or_else(|| self.det_berkowitz(m))),
            DetMethod::LU => {
                if m.rows == 0 {
                    return Ok(self.one());
                }
                let mut unknown_pivot = false;
                let decomposed = self.lu_kernel::<P::Error>(
                    m,
                    false,
                    false,
                    &mut |col| {
                        let mut undecided = vec![];
                        for (i, x) in col.iter().enumerate() {
                            let v = p.test(x)?;
                            if p.eq(&v, false)? {
                                return Ok((Some((i, x.clone())), vec![]));
                            }
                            if p.unknown(&v) {
                                undecided.push((i, x.clone()));
                            }
                        }
                        let mut nd = vec![];
                        if lu_simplify {
                            for (i, x) in &undecided {
                                let (v, changed) = p.simplify_changed(x)?;
                                if !changed {
                                    continue;
                                }
                                nd.push((*i, v.clone()));
                                let z = p.test(&v)?;
                                if p.eq(&z, false)? {
                                    return Ok((Some((*i, v)), nd));
                                }
                            }
                        }
                        let mut open = false;
                        for (i, x) in undecided {
                            match self.elimination_equals_zero(&x).map_err(P::Error::from)? {
                                Some(false) => return Ok((Some((i, x)), nd)),
                                Some(true) => {}
                                None => open = true,
                            }
                        }
                        if open {
                            unknown_pivot = true;
                            return Err(MatrixError::Value(String::new()).into());
                        }
                        Ok((None, nd))
                    },
                    &mut |_| Ok(None),
                );
                if unknown_pivot {
                    return Ok(self.det_berkowitz(m));
                }
                let (lu, swaps) = decomposed?;
                let v = p.test(lu.get(lu.rows - 1, lu.rows - 1))?;
                if p.truth(&v)? {
                    return Ok(self.zero());
                }
                let mut d = self.int(if swaps.len() % 2 == 1 { -1 } else { 1 });
                for i in 0..lu.rows {
                    d = self.op_mul(&d, lu.get(i, i));
                }
                Ok(d)
            }
            _ => self.matrix_det_method(m, method).map_err(P::Error::from),
        }
    }
    fn verify_invertible_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        p: &mut P,
    ) -> Result<Expr, P::Error> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("A Matrix must be square to invert.".into()).into());
        }
        let d = self
            .matrix_det(m, DetMethod::Berkowitz)
            .map_err(P::Error::from)?;
        let zero = self.elimination_equals_zero(&d).map_err(P::Error::from)?;
        let mut singular = zero == Some(true);
        let asked = p.is_given()
            && !singular
            && matches!(
                self.equals(&d, &self.zero()),
                Ok(None) | Err(crate::Error::Unsupported(_))
            );
        if zero.is_none() || asked {
            let (r, _) = self
                .matrix_rref_with(
                    m,
                    true,
                    &mut super::NativeElimination {
                        context: self,
                        zero: ZeroTest::IsZero,
                    },
                )
                .map_err(P::Error::from)?;
            for j in 0..r.rows {
                let v = p.test(r.get(j, j))?;
                if p.truth(&v)? {
                    singular = true;
                    break;
                }
            }
            if !singular && zero.is_none() {
                self.vanishing_divisor(&d).map_err(P::Error::from)?;
            }
        }
        if singular {
            return Err(
                MatrixError::NonInvertible("Matrix det == 0; not invertible.".into()).into(),
            );
        }
        Ok(d)
    }
    fn matrix_inverse_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        method: &str,
        p: &mut P,
    ) -> Result<Matrix, P::Error> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("A Matrix must be square to invert.".into()).into());
        }
        match method {
            "GE" => {
                let n = m.rows;
                let (r, pivots) =
                    self.matrix_rref_with(&m.hstack(&Matrix::eye(self, n)), true, p)?;
                let mut singular = !pivots.iter().take(n).copied().eq(0..n);
                if p.is_given() {
                    for j in 0..r.rows {
                        let v = p.test(r.get(j, j))?;
                        if p.truth(&v)? {
                            singular = true;
                            break;
                        }
                    }
                }
                if singular {
                    return Err(MatrixError::NonInvertible(
                        "Matrix det == 0; not invertible.".into(),
                    )
                    .into());
                }
                Ok(r.slice(0..n, n..2 * n))
            }
            "ADJ" => {
                let d = self.verify_invertible_with(m, p)?;
                let adj = self
                    .matrix_adjugate(m, DetMethod::Berkowitz)
                    .map_err(P::Error::from)?;
                Ok(self.matrix_scalar_mul(&adj, &self.op_div(&self.one(), &d), false))
            }
            "LU" => {
                if m.data.iter().any(|e| !self.free_symbols(e).is_empty()) {
                    self.verify_invertible_with(m, p)?;
                }
                self.matrix_lu_solve(m, &Matrix::eye(self, m.rows))
                    .map_err(P::Error::from)
            }
            "BLOCK" => self.matrix_inverse_block(m).map_err(P::Error::from),
            _ => Err(MatrixError::Value("Inversion method unrecognized".into()).into()),
        }
    }
    fn matrix_inverse_block(&self, m: &Matrix) -> MResult<Matrix> {
        let lu = |m: &Matrix| {
            self.matrix_inverse_with(
                m,
                "LU",
                &mut super::NativeElimination {
                    context: self,
                    zero: ZeroTest::IsZero,
                },
            )
        };
        let i = m.rows;
        if i <= 20 {
            return lu(m);
        }
        let h = i / 2;
        let a = m.slice(0..h, 0..h);
        let b = m.slice(0..h, h..m.cols);
        let c = m.slice(h..i, 0..h);
        let d = m.slice(h..i, h..m.cols);
        let d_inv = match self.matrix_inverse_block(&d) {
            Err(MatrixError::NonInvertible(_)) => return lu(m),
            r => r?,
        };
        let mul = |x: &Matrix, y: &Matrix| self.matrix_multiply(x, y, None);
        let b_d_i = mul(&b, &d_inv);
        let bdc = mul(&b_d_i, &c);
        let a_n = self.matrix_sub(&a, &bdc);
        let a_n = match self.matrix_inverse_block(&a_n) {
            Err(MatrixError::NonInvertible(_)) => return lu(m),
            r => r?,
        };
        let b_n = mul(&self.matrix_neg(&a_n), &b_d_i);
        let dc = mul(&d_inv, &c);
        let c_n = mul(&self.matrix_neg(&dc), &a_n);
        let d_n = self.matrix_add(&d_inv, &mul(&dc, &self.matrix_neg(&b_n)));
        let top = a_n.hstack(&b_n);
        let bottom = c_n.hstack(&d_n);
        let mut data = top.data;
        data.extend(bottom.data);
        Ok(Matrix::new(i, m.cols, data))
    }
    fn matrix_cofactor(&self, m: &Matrix, i: usize, j: usize, method: DetMethod) -> MResult<Expr> {
        if !m.is_square() || m.rows < 1 {
            return Err(MatrixError::NonSquare(String::new()));
        }
        let rows: Vec<usize> = (0..m.rows).filter(|&a| a != i).collect();
        let cols: Vec<usize> = (0..m.cols).filter(|&a| a != j).collect();
        let minor = self.matrix_det(&m.extract(&rows, &cols), method)?;
        let sign = self.int(if (i + j) % 2 == 1 { -1 } else { 1 });
        Ok(self.op_mul(&sign, &minor))
    }
    fn matrix_adjugate(&self, m: &Matrix, method: DetMethod) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        let cof = Matrix::from_fn(m.rows, m.cols, |i, j| self.matrix_cofactor(m, i, j, method))?;
        Ok(cof.transpose())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DetContextInternal {
    fn det_block(&self, block: &Matrix, method: DetMethod) -> Expr;
    /// `_det_berkowitz`.
    fn det_berkowitz(&self, m: &Matrix) -> Expr;
    /// `_berkowitz_vector`: the coefficients of the characteristic
    /// polynomial, as a column.
    fn berkowitz_vector(&self, m: &Matrix) -> Matrix;
    /// `_berkowitz_toeplitz_matrix`.
    fn berkowitz_toeplitz(&self, m: &Matrix) -> (Matrix, Matrix);
    fn lu_with_zero<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rankcheck: bool,
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
        solving: bool,
    ) -> Result<(Matrix, Vec<(usize, usize)>), E>;
    fn lu_kernel<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rankcheck: bool,
        solving: bool,
        pivot: &mut impl FnMut(&[Expr]) -> Result<(Option<(usize, Expr)>, Vec<(usize, Expr)>), E>,
        rank_zero: &mut impl FnMut(&Expr) -> Result<Option<bool>, E>,
    ) -> Result<(Matrix, Vec<(usize, usize)>), E>;
    /// `_find_reasonable_pivot_naive(col, _iszero, simpfunc=None)`.
    fn find_pivot_naive<E>(
        &self,
        col: &[Expr],
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
    ) -> Result<Option<(usize, Expr)>, E>;
    /// `_det_bird`: Bird's division-free algorithm (dense arithmetic:
    /// sums are left folds from zero).
    fn det_bird(&self, m: &Matrix) -> Expr;
    /// `_det_laplace`: cofactor expansion along the first row.
    fn det_laplace(&self, m: &Matrix) -> Expr;
    fn det_laplace_rec(&self, m: &Matrix, memo: &mut hashbrown::HashMap<Vec<Expr>, Expr>) -> Expr;
    /// Whether a pivot is zero for all values of its symbols.
    fn elimination_equals_zero(&self, e: &Expr) -> MResult<Option<bool>>;
    /// The same for one to divide by, an error if it can't be told.
    fn vanishing_divisor(&self, e: &Expr) -> MResult<bool>;
    /// Whether a square matrix is regular beyond doubt at some values of its
    /// symbols: its determinant isn't small against the size of its rows.
    fn has_regular_values(&self, m: &Matrix) -> MResult<bool>;
    fn bareiss_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        old: &Expr,
        p: &mut P,
    ) -> Result<Option<Expr>, P::Error>;
}

/// The place of the largest absolute value in a column of real numbers with
/// a `Float`, the first one of equal values.
fn largest_of_floats(col: &[Expr]) -> Option<usize> {
    let numbers: Vec<Number> = col
        .iter()
        .map(|x| x.context().number_abs(x).as_number().cloned())
        .collect::<Option<_>>()?;
    if !numbers.iter().any(|n| matches!(n, Number::Float(_))) {
        return None;
    }
    let mut best = 0;
    for i in 1..numbers.len() {
        if numbers[i].cmp_value(&numbers[best]) == std::cmp::Ordering::Greater {
            best = i;
        }
    }
    Some(best)
}

impl DetContextInternal for crate::Context {
    fn det_block(&self, block: &Matrix, method: DetMethod) -> Expr {
        match method {
            DetMethod::Bareiss => unreachable!("handled by matrix_det_method"),
            DetMethod::Berkowitz => self.det_berkowitz(block),
            DetMethod::LU => unreachable!("handled by matrix_det_method"),
            DetMethod::Bird => self.det_bird(block),
            DetMethod::Laplace => self.det_laplace(block),
            DetMethod::DomainGE => unreachable!("handled by the callers"),
        }
    }
    fn det_berkowitz(&self, m: &Matrix) -> Expr {
        if m.rows == 0 {
            return self.one();
        }
        let v = self.berkowitz_vector(m);
        let n = v.rows;
        let sign = if (n - 1) % 2 == 1 { -1 } else { 1 };
        self.op_mul(&self.int(sign), v.get(n - 1, 0))
    }
    fn berkowitz_vector(&self, m: &Matrix) -> Matrix {
        if m.rows == 0 {
            return Matrix::new(1, 1, vec![self.one()]);
        }
        if m.rows == 1 {
            return Matrix::new(2, 1, vec![self.one(), self.neg_(m.get(0, 0))]);
        }
        let (sub, toeplitz) = self.berkowitz_toeplitz(m);
        self.matrix_multiply(&toeplitz, &self.berkowitz_vector(&sub), None)
    }
    fn berkowitz_toeplitz(&self, m: &Matrix) -> (Matrix, Matrix) {
        let n = m.rows;
        let a = m.get(0, 0);
        let r = m.slice(0..1, 1..m.cols);
        let c = m.slice(1..n, 0..1);
        let sub = m.slice(1..n, 1..m.cols);
        let mut diags = vec![c];
        for i in 0..n - 2 {
            let next = self.matrix_multiply(&sub, &diags[i], None);
            diags.push(next);
        }
        let neg_r = self.matrix_neg(&r);
        let mut d = vec![self.one(), self.neg_(a)];
        for v in &diags {
            d.push(self.matrix_multiply(&neg_r, v, None).get(0, 0).clone());
        }
        let t = Matrix::from_fn(m.cols + 1, n, |i, j| {
            Ok(if j > i { self.zero() } else { d[i - j].clone() })
        })
        .expect("infallible");
        (sub, t)
    }
    fn lu_with_zero<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rankcheck: bool,
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
        solving: bool,
    ) -> Result<(Matrix, Vec<(usize, usize)>), E> {
        let zero = std::cell::RefCell::new(zero);
        // What the given test leaves open the shared one decides.
        let decided = |e: &Expr, known: Option<bool>| -> Result<Option<bool>, E> {
            match known {
                None => self.vanishes(e).map_err(|e| MatrixError::from(e).into()),
                known => Ok(known),
            }
        };
        self.lu_kernel(
            m,
            rankcheck,
            solving,
            &mut |col| {
                // The given test is asked once for each element.
                let mut answers: crate::hash::ExprMap<Option<bool>> = Default::default();
                let mut ask = |e: &Expr, truth: bool| -> Result<Option<bool>, E> {
                    let answer = (*zero.borrow_mut())(e, truth)?;
                    answers.insert(e.clone(), answer);
                    Ok(answer)
                };
                // Rounding errors grow with a small pivot, to the whole value.
                if solving && let Some(i) = largest_of_floats(col) {
                    let known = ask(&col[i], false)?;
                    if decided(&col[i], known)? == Some(false) {
                        return Ok((Some((i, col[i].clone())), vec![]));
                    }
                }
                let first = self.find_pivot_naive(col, &mut ask)?;
                let Some((offset, _)) = first else {
                    return Ok((None, vec![]));
                };
                let mut open = None;
                for (i, v) in col.iter().enumerate().skip(offset) {
                    let known = match answers.get(v) {
                        Some(known) => *known,
                        None => (*zero.borrow_mut())(v, false)?,
                    };
                    match decided(v, known)? {
                        Some(false) => return Ok((Some((i, v.clone())), vec![])),
                        None if open.is_none() => open = Some((i, v.clone())),
                        _ => {}
                    }
                }
                if let Some((_, v)) = &open {
                    self.vanishing_divisor(v)?;
                }
                Ok((open, vec![]))
            },
            &mut |e| {
                let answer = (*zero.borrow_mut())(e, true)?;
                let known = decided(e, answer)?;
                if known.is_none() {
                    self.vanishing_divisor(e)?;
                }
                Ok(known)
            },
        )
    }
    fn lu_kernel<E: From<MatrixError>>(
        &self,
        m: &Matrix,
        rankcheck: bool,
        solving: bool,
        pivot: &mut impl FnMut(&[Expr]) -> Result<(Option<(usize, Expr)>, Vec<(usize, Expr)>), E>,
        rank_zero: &mut impl FnMut(&Expr) -> Result<Option<bool>, E>,
    ) -> Result<(Matrix, Vec<(usize, usize)>), E> {
        let rank_error = || {
            E::from(if solving {
                MatrixError::NonInvertible("Matrix det == 0; not invertible.".into())
            } else {
                MatrixError::Value(RANK_MSG.into())
            })
        };
        let mut lu = m.clone();
        if m.rows == 0 || m.cols == 0 {
            return Ok((Matrix::zeros(self, m.rows, m.cols), vec![]));
        }
        let mut swaps = vec![];
        let mut pivot_col = 0;
        for pivot_row in 0..lu.rows - 1 {
            let mut iszeropivot = true;
            let mut found: Option<(usize, Expr)> = None;
            let mut last_offset = None;
            let mut updates = vec![];
            while pivot_col != m.cols && iszeropivot {
                let sub_col: Vec<Expr> = (pivot_row..m.rows)
                    .map(|r| lu.get(r, pivot_col).clone())
                    .collect();
                let (p, nd) = pivot(&sub_col)?;
                updates = nd;
                last_offset = p.as_ref().map(|(o, _)| *o);
                iszeropivot = p.is_none();
                if iszeropivot {
                    pivot_col += 1;
                } else {
                    found = p;
                }
            }
            if rankcheck && pivot_col != pivot_row {
                return Err(rank_error());
            }
            let Some((offset, _)) = found else {
                if last_offset.is_none() {
                    return Ok((lu, swaps));
                }
                unreachable!("a pivot offset without a value");
            };
            for (i, v) in updates {
                lu.setitem(self, pivot_row + i, pivot_col, v);
            }
            let candidate = pivot_row + offset;
            if pivot_row != candidate {
                swaps.push((pivot_row, candidate));
                for j in 0..pivot_row {
                    let (a, b) = (lu.get(pivot_row, j).clone(), lu.get(candidate, j).clone());
                    lu.setitem(self, pivot_row, j, b);
                    lu.setitem(self, candidate, j, a);
                }
                for j in pivot_col..lu.cols {
                    let (a, b) = (lu.get(pivot_row, j).clone(), lu.get(candidate, j).clone());
                    lu.setitem(self, pivot_row, j, b);
                    lu.setitem(self, candidate, j, a);
                }
            }
            let start_col = pivot_col + 1;
            for row in pivot_row + 1..lu.rows {
                let numerator = lu.get(row, pivot_col);
                let denominator = lu.get(pivot_row, pivot_col);
                if matches!(numerator.as_number(), Some(Number::Float(_)))
                    && matches!(denominator.as_number(),Some(Number::Float(f)) if f.is_zero())
                {
                    return Err(MatrixError::Core(crate::Error::ZeroDivision(String::new())).into());
                }
                let f = self.op_div(numerator, denominator);
                let f = self.isimp_off(&f);
                lu.setitem(self, row, pivot_row, f);
                for c in start_col..lu.cols {
                    let v = self.op_sub(
                        lu.get(row, c),
                        &self.op_mul(lu.get(row, pivot_row), lu.get(pivot_row, c)),
                    );
                    lu.setitem(self, row, c, self.isimp_off(&v));
                }
            }
            if pivot_row != pivot_col {
                for row in pivot_row + 1..lu.rows {
                    lu.setitem(self, row, pivot_col, self.zero());
                }
            }
            pivot_col += 1;
            if pivot_col == lu.cols {
                return Ok((lu, swaps));
            }
        }
        if rankcheck {
            let k = lu.rows.min(lu.cols) - 1;
            if rank_zero(lu.get(k, k))? == Some(true) {
                return Err(rank_error());
            }
        }
        Ok((lu, swaps))
    }
    fn find_pivot_naive<E>(
        &self,
        col: &[Expr],
        zero: &mut impl FnMut(&Expr, bool) -> Result<Option<bool>, E>,
    ) -> Result<Option<(usize, Expr)>, E> {
        let mut first_undecided = None;
        for (i, v) in col.iter().enumerate() {
            match zero(v, false)? {
                Some(false) => return Ok(Some((i, v.clone()))),
                None if first_undecided.is_none() => first_undecided = Some((i, v.clone())),
                _ => {}
            }
        }
        Ok(first_undecided)
    }
    fn det_bird(&self, m: &Matrix) -> Expr {
        let n = m.rows;
        if n == 0 {
            return self.one();
        }
        let ddm_matmul = |x: &Matrix, y: &Matrix| -> Matrix {
            Matrix::from_fn(x.rows, y.cols, |i, j| {
                Ok(self.op_sum((0..x.cols).map(|k| self.op_mul(x.get(i, k), y.get(k, j)))))
            })
            .expect("infallible")
        };
        let mu = |x: &Matrix| -> Matrix {
            let n = x.rows;
            let mut total = self.zero();
            let mut diag_sums = vec![self.zero()];
            for i in (1..n).rev() {
                total = self.op_sub(&total, x.get(i, i));
                diag_sums.push(total.clone());
            }
            diag_sums.reverse();
            Matrix::from_fn(n, n, |i, j| {
                Ok(match j.cmp(&i) {
                    std::cmp::Ordering::Less => self.zero(),
                    std::cmp::Ordering::Equal => diag_sums[i].clone(),
                    std::cmp::Ordering::Greater => x.get(i, j).clone(),
                })
            })
            .expect("infallible")
        };
        let mut f = m.clone();
        for _ in 0..n - 1 {
            f = ddm_matmul(&mu(&f), m);
        }
        let d = f.get(0, 0).clone();
        if n % 2 == 0 { self.neg_(&d) } else { d }
    }
    fn det_laplace(&self, m: &Matrix) -> Expr {
        if m.rows == 0 {
            return self.one();
        }
        // Source __det_laplace is memoized: identical minors must not be
        // expanded factorially. Scope this memo to the determinant so that
        // it cannot retain expressions/contexts between independent calls.
        self.det_laplace_rec(m, &mut hashbrown::HashMap::new())
    }
    fn det_laplace_rec(&self, m: &Matrix, memo: &mut hashbrown::HashMap<Vec<Expr>, Expr>) -> Expr {
        if let Some(value) = memo.get(&m.data) {
            return value.clone();
        }
        let n = m.rows;
        let value = match n {
            1 => m.data[0].clone(),
            2 => self.op_sub(
                &self.op_mul(m.get(0, 0), m.get(1, 1)),
                &self.op_mul(m.get(0, 1), m.get(1, 0)),
            ),
            _ => self.op_sum((0..n).map(|i| {
                let sign = self.int(if i % 2 == 1 { -1 } else { 1 });
                let t = self.op_mul(&sign, m.get(0, i));
                let rows: Vec<usize> = (1..n).collect();
                let cols: Vec<usize> = (0..n).filter(|&j| j != i).collect();
                self.op_mul(&t, &self.det_laplace_rec(&m.extract(&rows, &cols), memo))
            })),
        };
        memo.insert(m.data.clone(), value.clone());
        value
    }
    fn elimination_equals_zero(&self, e: &Expr) -> MResult<Option<bool>> {
        self.vanishes(e).map_err(MatrixError::from)
    }
    fn has_regular_values(&self, m: &Matrix) -> MResult<bool> {
        let n = m.rows;
        let Some(mut a) = self.values_somewhere(&m.data)? else {
            return Ok(false);
        };
        // Rows of size one, and elimination with the largest pivots.
        for row in a.chunks_mut(n.max(1)) {
            let size = row.iter().map(|z| z.norm()).fold(0.0, f64::max);
            if size == 0.0 {
                return Ok(false);
            }
            row.iter_mut().for_each(|z| *z /= size);
        }
        for col in 0..n {
            let size = |r: &usize| a[r * n + col].norm();
            let Some(p) = (col..n).max_by(|r, s| size(r).total_cmp(&size(s))) else {
                return Ok(false);
            };
            if size(&p) < 1e-7 {
                return Ok(false);
            }
            for j in 0..n {
                a.swap(col * n + j, p * n + j);
            }
            for r in col + 1..n {
                let factor = a[r * n + col] / a[col * n + col];
                for j in col..n {
                    let step = factor * a[col * n + j];
                    a[r * n + j] -= step;
                }
            }
        }
        Ok(true)
    }
    fn vanishing_divisor(&self, e: &Expr) -> MResult<bool> {
        self.vanishes_for_certain(e).map_err(MatrixError::from)
    }
    fn bareiss_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        old: &Expr,
        p: &mut P,
    ) -> Result<Option<Expr>, P::Error> {
        if m.rows == 0 {
            return Ok(Some(self.one()));
        }
        if m.rows == 1 {
            return Ok(Some(m.get(0, 0).clone()));
        }
        let pivot = self.find_pivot_with(&m.col(0), p)?;
        if pivot.undecided {
            return Ok(None);
        }
        let (Some(i), Some(v)) = (pivot.offset, pivot.value) else {
            return Ok(Some(self.zero()));
        };
        let rows: Vec<_> = (0..m.rows).filter(|&r| r != i).collect();
        let mut data = vec![];
        for &r in &rows {
            for j in 1..m.cols {
                let e = self.op_div(
                    &self.op_sub(
                        &self.op_mul(&v, m.get(r, j)),
                        &self.op_mul(m.get(i, j), m.get(r, 0)),
                    ),
                    old,
                );
                data.push(if super::intermediate_simp(true, None) {
                    self.dotprodsimp(&e)
                } else if !e.args().is_empty() {
                    self.cancel(&e, &[]).unwrap_or(e)
                } else {
                    e
                });
            }
        }
        let sub = Matrix::new(m.rows - 1, m.cols - 1, data);
        let sign = self.int(if i % 2 == 1 { -1 } else { 1 });
        Ok(self
            .bareiss_with(&sub, &v, p)?
            .map(|rest| self.op_mul(&sign, &rest)))
    }
}

/// Split the shared LU workspace into its unit-lower and upper factors.
/// For a rectangular input, L is square and U has the original shape.
pub fn split_lu(c: &crate::Context, packed: &Matrix) -> (Matrix, Matrix) {
    let lower = Matrix::new(
        packed.rows,
        packed.rows,
        (0..packed.rows)
            .flat_map(|i| {
                (0..packed.rows).map(move |j| {
                    if i == j {
                        c.one()
                    } else if i > j && j < packed.cols {
                        packed.get(i, j).clone()
                    } else {
                        c.zero()
                    }
                })
            })
            .collect(),
    );
    let upper = Matrix::new(
        packed.rows,
        packed.cols,
        (0..packed.rows)
            .flat_map(|i| {
                (0..packed.cols).map(move |j| {
                    if i <= j {
                        packed.get(i, j).clone()
                    } else {
                        c.zero()
                    }
                })
            })
            .collect(),
    );
    (lower, upper)
}
