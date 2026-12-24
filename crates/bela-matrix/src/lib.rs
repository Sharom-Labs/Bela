//! Dense matrices of expressions, as SymPy's `Matrix` (`MutableDenseMatrix`)
//! computes with them.
//!
//! SymPy 1.14 stores a matrix as a sparse `DomainMatrix` over `ZZ`, `QQ` or
//! `EXRAW` (`sympy/matrices/repmatrix.py`, `sympy/polys/matrices/sdm.py`):
//! zero entries aren't stored and arithmetic only touches stored entries.
//! Here a matrix is a dense list of entries, and an entry is "stored" unless
//! it is `Integer(0)` (a `Float(0.0)` given to the constructor is stored;
//! one computed by an operation is dropped, i.e. becomes `Integer(0)`).
//! Over `ZZ` and `QQ` the results are numbers, which don't depend on the
//! order of the arithmetic, so one implementation with expression
//! arithmetic serves all three domains.
//!
//! The algorithms are ported from SymPy 1.14 (`sympy/matrices/*.py`,
//! `sympy/polys/matrices/*.py`, `sympy/simplify/simplify.py`'s
//! `dotprodsimp`), Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub use crate::matrix_data::image;
pub use crate::matrix_data::{
    ElementaryOp, EntryDomain, EntryLayout, MResult, Matrix, MatrixError, MatrixStorage,
    StoredIterator, StoredRepresentation, falsy, permutation_map, stored,
};
mod analytic;
mod install;
pub use install::install;
mod calculus;
mod decompose;
mod definite;
mod det;
pub mod dm;
mod eigen;
mod eigen_mpmath;
mod functions;
mod graph;
mod householder;
mod jordan;
pub mod native;
mod permanent;
mod policy;
pub mod predicates;
mod pyops;
mod qr_witness;
mod reduce;
mod rref_dm;
mod solve;
mod sparse;
mod vectors;

pub use calculus::jacobian_shape;
pub use definite::Definiteness;
pub use det::{DetMethod, Pivot, ZeroTest, split_lu};
pub use eigen::EigenPart;
pub use functions::MatrixPow;
pub use jordan::{Eigenvals, Eigenvect};
pub use policy::{EliminationPolicy, NativeElimination};
pub use predicates::Structure;
pub use reduce::RowReduced;
pub use solve::GaussJordan;
pub use vectors::Conjugate;

use crate::expr::{Context, Expr, Node};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::sympy_args;

// SymPy's `_dotprodsimp_state.state`, set by `with dotprodsimp(x):`.
use crate::build::memo::DOTPRODSIMP;

/// Set SymPy's global `dotprodsimp` state (per thread, as in SymPy).
pub fn set_dotprodsimp_state(state: Option<bool>) {
    DOTPRODSIMP.set(state);
}

/// SymPy's global `dotprodsimp` state.
pub fn dotprodsimp_state() -> Option<bool> {
    DOTPRODSIMP.get()
}

/// `_get_intermediate_simp_bool(default, dotprodsimp)`: whether to
/// simplify intermediate results with `dotprodsimp`.
pub(crate) fn intermediate_simp(default: bool, arg: Option<bool>) -> bool {
    let state = dotprodsimp_state();
    if arg == Some(false) || state == Some(false) {
        false
    } else if arg == Some(true) || state == Some(true) {
        true
    } else {
        default
    }
}

/// How `M**n` multiplies (`MatrixBase.pow`'s `method`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowMethod {
    /// `method=None`: by default repeated squaring with `dotprodsimp`.
    Auto,
    /// `method='multiply'`: repeated squaring.
    Multiply,
    /// `method='mulsimp'`: repeated squaring with `dotprodsimp`.
    MulSimp,
}

#[cfg(test)]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootContext {
    /// `A.multiply(B, dotprodsimp=arg)`.
    fn matrix_multiply(&self, a: &Matrix, b: &Matrix, arg: Option<bool>) -> Matrix;
    /// `M**n` for an integer `n` (`MatrixBase.pow` with the default
    /// method: the inverse for a negative power, then repeated squaring
    /// with `dotprodsimp`).
    fn matrix_pow(&self, m: &Matrix, n: &crate::Integer, method: PowMethod) -> MResult<Matrix>;
    /// `M._eval_pow_by_recursion(n)` for `n >= 1`.
    fn matrix_pow_by_recursion(&self, a: &Matrix, n: &crate::Integer) -> MResult<Matrix>;
    /// `M.is_diagonal()`: every stored entry is on the diagonal.
    fn matrix_is_diagonal(&self, m: &Matrix) -> bool;
    /// `dotprodsimp(expr)`.
    fn dotprodsimp(&self, e: &Expr) -> Expr;
    /// `dotprodsimp(expr, withsimp=True)`.
    fn dotprodsimp_with(&self, e: &Expr) -> (Expr, bool);
    /// Source `MatrixBase.is_nilpotent`: compare the characteristic polynomial
    /// structurally to x**rows. Inexact leading coefficients remain distinct.
    fn matrix_is_nilpotent(&self, matrix: &Matrix) -> MResult<bool>;
}

impl RootContext for crate::Context {
    fn matrix_multiply(&self, a: &Matrix, b: &Matrix, arg: Option<bool>) -> Matrix {
        let mut m = self.matrix_mul(a, b);
        if intermediate_simp(false, arg) {
            for e in &mut m.data {
                *e = self.dotprodsimp(e);
            }
        }
        m
    }
    fn matrix_pow(&self, m: &Matrix, n: &crate::Integer, method: PowMethod) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        if n.is_zero() {
            return Ok(Matrix::eye(self, m.rows));
        }
        if n.is_one() {
            return Ok(m.clone());
        }
        let ex = self.integer(n.clone());
        if self.matrix_is_diagonal(m) {
            return Matrix::from_fn(m.rows, m.cols, |i, j| {
                Ok(if i == j {
                    self.pow_(m.get(i, j), &ex)
                } else {
                    self.zero()
                })
            });
        }
        if m.rows == 1 {
            return Ok(Matrix::new(1, 1, vec![self.pow_(&m.data[0], &ex)]));
        }
        let (mut a, mut e) = (m.clone(), n.clone());
        if e.is_negative() {
            e = e.neg();
            a = self.matrix_inv(&a)?;
        }
        let big = |limit: i64| e.to_i64().is_none_or(|v| v > limit);
        let simp = match method {
            PowMethod::Auto => {
                if m.rows == 2 && big(100_000) {
                    return self.matrix_pow_jordan(&a, &self.integer(e.clone()));
                }
                let simp = intermediate_simp(true, None);
                if !simp && big(10_000) {
                    return self.matrix_pow_cayley(&a, &e);
                }
                simp
            }
            PowMethod::Multiply => false,
            PowMethod::MulSimp => true,
        };
        let e = e
            .to_i64()
            .ok_or_else(|| MatrixError::NotImplemented("a huge matrix power".into()))?
            as u64;
        if simp {
            if let Some(power) = self.matrix_pow_polynomial(&a, e)? {
                return Ok(power);
            }
            let mut prevsimp = vec![true; a.data.len()];
            Ok(self.pow_by_recursion_dotprodsimp(&a, e, &mut prevsimp))
        } else {
            Ok(self.pow_by_recursion(&a, e))
        }
    }
    fn matrix_pow_by_recursion(&self, a: &Matrix, n: &crate::Integer) -> MResult<Matrix> {
        match n.to_i64() {
            Some(v) if v >= 1 => Ok(self.pow_by_recursion(a, v as u64)),
            _ => Err(MatrixError::NotImplemented(
                "a power by recursion that is not a positive integer".into(),
            )),
        }
    }
    fn matrix_is_diagonal(&self, m: &Matrix) -> bool {
        (0..m.rows).all(|i| (0..m.cols).all(|j| i == j || !stored(m.get(i, j))))
    }
    fn dotprodsimp(&self, e: &Expr) -> Expr {
        self.dotprodsimp_with(e).0
    }
    fn dotprodsimp_with(&self, e: &Expr) -> (Expr, bool) {
        let mut expr = e.clone();
        let mut simplified = false;
        if !matches!(expr.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
            return (expr, simplified);
        }
        let hints = crate::Hints {
            deep: true,
            power_base: false,
            power_exp: false,
            mul: true,
            log: false,
            multinomial: true,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        let expr2 = self.expand_with(&expr, &hints);
        if expr2 != expr {
            expr = expr2;
            simplified = true;
        }
        let (exprops, ratfunc) = self.count_ops_alg(&expr);
        if exprops >= 6 {
            if ratfunc {
                let mut dummies: Vec<(Expr, Expr)> = Vec::new();
                let mut memo = ExprMap::default();
                let expr2 = self.nonalg_subs_dummies(&expr, &mut dummies, &mut memo);
                if expr2 == expr || self.count_ops_alg(&expr2).0 >= 6 {
                    if let Ok(expr3) = self.cancel(&expr2, &[]) {
                        if expr3 != expr2 {
                            let mut r = expr3;
                            for (orig, d) in &dummies {
                                r = self.subs_(&r, d, orig).unwrap_or(r);
                            }
                            expr = r;
                            simplified = true;
                        }
                    }
                }
            }
        } else if exprops == 5 && self.dotprodsimp_special(&expr) {
            let expr2 = self.together_(&expr);
            if self.count_ops_alg(&expr2).0 < exprops {
                expr = expr2;
                simplified = true;
            }
        } else {
            simplified = true;
        }
        (expr, simplified)
    }
    fn matrix_is_nilpotent(&self, matrix: &Matrix) -> MResult<bool> {
        self.check_all(&matrix.data)?;
        // Source tests truthiness before squareness, including empty rectangles.
        if matrix.data.is_empty() {
            return Ok(true);
        }
        if !matrix.is_square() {
            return Err(MatrixError::NonSquare(
                "Nilpotency is valid only for square matrices".into(),
            ));
        }
        for entry in &matrix.data {
            vectors::check_scalar_method(entry, "as_coeff_Add")?;
        }
        let (coefficients, _) = self.matrix_charpoly(matrix)?;
        Ok(coefficients.first() == Some(&self.one())
            && coefficients.iter().skip(1).all(Expr::is_zero))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    /// `_get_intermediate_simp(_dotprodsimp)(e)`: `dotprodsimp` unless
    /// turned off.
    fn isimp_on(&self, e: &Expr) -> Expr;
    /// `_get_intermediate_simp()(e)`: `dotprodsimp` only when turned on.
    fn isimp_off(&self, e: &Expr) -> Expr;
    /// `_eval_pow_by_recursion`.
    fn pow_by_recursion(&self, a: &Matrix, num: u64) -> Matrix;
    /// `_eval_pow_by_recursion_dotprodsimp`.
    fn pow_by_recursion_dotprodsimp(&self, a: &Matrix, num: u64, prevsimp: &mut [bool]) -> Matrix;
    /// The "very special case" of `dotprodsimp`: `x/(x-1) - 1/(x-1)`.
    fn dotprodsimp_special(&self, e: &Expr) -> bool;
    /// `count_ops_alg` of `dotprodsimp`: the algebraic operations of the
    /// top level and whether rational functions may be present.
    fn count_ops_alg(&self, e: &Expr) -> (i64, bool);
    /// `nonalg_subs_dummies`: replace the non-algebraic subexpressions by
    /// dummies (recorded in creation order as `(expr, dummy)`).
    fn nonalg_subs_dummies(
        &self,
        e: &Expr,
        dummies: &mut Vec<(Expr, Expr)>,
        memo: &mut ExprMap<Expr>,
    ) -> Expr;
    /// `expr.func(*args)` for an `Add`, `Mul` or `Pow` with args in SymPy's
    /// order.
    fn rebuild_sympy(&self, e: &Expr, args: Vec<Expr>) -> Expr;
}

impl RootContextInternal for crate::Context {
    fn isimp_on(&self, e: &Expr) -> Expr {
        if intermediate_simp(true, None) {
            self.dotprodsimp(e)
        } else {
            e.clone()
        }
    }
    fn isimp_off(&self, e: &Expr) -> Expr {
        if intermediate_simp(false, None) {
            self.dotprodsimp(e)
        } else {
            e.clone()
        }
    }
    fn pow_by_recursion(&self, a: &Matrix, num: u64) -> Matrix {
        if num == 1 {
            return a.clone();
        }
        let (x, y) = if num % 2 == 1 {
            (a.clone(), self.pow_by_recursion(a, num - 1))
        } else {
            let h = self.pow_by_recursion(a, num / 2);
            (h.clone(), h)
        };
        self.matrix_multiply(&x, &y, None)
    }
    fn pow_by_recursion_dotprodsimp(&self, a: &Matrix, num: u64, prevsimp: &mut [bool]) -> Matrix {
        if num == 1 {
            return a.clone();
        }
        let (x, y) = if num % 2 == 1 {
            (
                a.clone(),
                self.pow_by_recursion_dotprodsimp(a, num - 1, prevsimp),
            )
        } else {
            let h = self.pow_by_recursion_dotprodsimp(a, num / 2, prevsimp);
            (h.clone(), h)
        };
        let mut m = self.matrix_mul(&x, &y);
        for (i, e) in m.data.iter_mut().enumerate() {
            if prevsimp[i] {
                let (v, s) = self.dotprodsimp_with(e);
                *e = v;
                prevsimp[i] = s;
            }
        }
        m
    }
    fn dotprodsimp_special(&self, e: &Expr) -> bool {
        if !matches!(e.node(), Node::Add(_)) {
            return false;
        }
        let args = sympy_args(e);
        let last_inv_pow = |t: &Expr| -> bool {
            if !matches!(t.node(), Node::Mul(_)) {
                return false;
            }
            let a = sympy_args(t);
            match a.last().map(Expr::node) {
                Some(Node::Pow([_, ex])) => ex.as_number().is_some_and(Number::is_minus_one),
                _ => false,
            }
        };
        last_inv_pow(&args[0]) && last_inv_pow(&args[1])
    }
    fn count_ops_alg(&self, e: &Expr) -> (i64, bool) {
        let mut ops: i64 = 0;
        let mut args = vec![e.clone()];
        let mut ratfunc = false;
        while let Some(mut a) = args.pop() {
            match a.node() {
                Node::Number(Number::Integer(_)) | Node::Number(Number::Rational(_)) => {
                    let (p, q) = a.as_number().unwrap().as_fraction().unwrap();
                    if !a.is_one() {
                        ops += i64::from(p.is_negative()) + i64::from(!q.is_one());
                    }
                }
                Node::Mul(_) => {
                    if self.could_extract_minus_sign(&a) {
                        ops += 1;
                        let sa = sympy_args(&a);
                        if sa[0].as_number().is_some_and(Number::is_minus_one) {
                            a = if sa.len() == 2 {
                                sa[1].clone()
                            } else {
                                self.raw_mul(sa[1..].to_vec())
                            };
                        } else {
                            a = self.neg_(&a);
                        }
                    }
                    let (n, d) = self.fraction(&a, false);
                    if let Some(Number::Integer(ni)) = n.as_number() {
                        ops += 1 + i64::from(ni.is_negative());
                        args.push(d);
                    } else if !d.is_one() {
                        if !matches!(d.as_number(), Some(Number::Integer(_))) {
                            args.push(d);
                            ratfunc = true;
                        }
                        ops += 1;
                        args.push(n);
                    } else {
                        let sa = sympy_args(&a);
                        ops += sa.len() as i64 - 1;
                        args.extend(sa);
                    }
                }
                Node::Add(xs) => {
                    let laargs = xs.len() as i64;
                    let mut negs = 0;
                    for ai in sympy_args(&a) {
                        if self.could_extract_minus_sign(&ai) {
                            negs += 1;
                            args.push(self.neg_(&ai));
                        } else {
                            args.push(ai);
                        }
                    }
                    ops += laargs - i64::from(negs != laargs);
                }
                Node::Pow([b, ex]) => {
                    ops += 1;
                    args.push(b.clone());
                    if !ratfunc {
                        ratfunc = crate::assume::facts(ex).negative() != Some(false);
                    }
                }
                _ => {}
            }
        }
        (ops, ratfunc)
    }
    fn nonalg_subs_dummies(
        &self,
        e: &Expr,
        dummies: &mut Vec<(Expr, Expr)>,
        memo: &mut ExprMap<Expr>,
    ) -> Expr {
        if e.args().is_empty() {
            return e.clone();
        }
        if matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
            let args = sympy_args(e);
            let mut new: Option<Vec<Expr>> = None;
            for (i, a) in args.iter().enumerate() {
                let c = crate::recursion::nested_or(
                    || a.clone(),
                    || self.nonalg_subs_dummies(a, dummies, memo),
                );
                if c == *a {
                    continue;
                }
                new.get_or_insert_with(|| args.clone())[i] = c;
            }
            return match new {
                None => e.clone(),
                Some(args) => self.rebuild_sympy(e, args),
            };
        }
        if let Some(d) = memo.get(e) {
            return d.clone();
        }
        let d = self.dummy(None, &[], None).expect("a dummy");
        memo.insert(e.clone(), d.clone());
        dummies.push((e.clone(), d.clone()));
        d
    }
    fn rebuild_sympy(&self, e: &Expr, args: Vec<Expr>) -> Expr {
        match e.node() {
            Node::Add(_) => self.add_(args),
            Node::Mul(_) => self.mul_(args),
            Node::Pow(_) => self.pow_(&args[0], &args[1]),
            _ => unreachable!("only Add, Mul and Pow"),
        }
    }
}

#[cfg(test)]
mod test_support;
