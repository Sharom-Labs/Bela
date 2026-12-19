//! SymPy's `Quaternion` (`sympy/algebras/quaternion.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause. A [`Quaternion`] is the four components plus the two
//! attributes SymPy keeps outside the arguments (`real_field` and the
//! fixed norm); the Python class wraps it as an expression node. Each
//! computation builds its components with the same Python operators, in
//! the same order, as SymPy's method does, so the results are SymPy's.
//!
//! - [`arith`]: addition, multiplication, conjugate, norm, inverse, powers.
//! - [`funcs`]: `exp`, `log`, `pow_cos_sin`, `angle`, `mensor` and the
//!   parts and tests (`axis`, `is_pure`, `parallel`, ...).
//! - [`rotations`]: axis-angle and rotation-matrix conversions.
//! - [`euler`]: Euler angles.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

pub mod arith;
pub mod euler;
pub mod funcs;
pub mod rotations;

pub use rotations::Rotation;
#[cfg(test)]
mod tests;

use crate::Result;
use crate::assume::{Fact, ask, is_number};
use crate::error::Error;
use crate::expr::{Expr, Func};

/// A quaternion `a + b*i + c*j + d*k`.
#[derive(Clone, Debug)]
pub struct Quaternion {
    pub a: Expr,
    pub b: Expr,
    pub c: Expr,
    pub d: Expr,
    /// Whether scalar complex operands are taken as `re + im*i`.
    pub real_field: bool,
    /// The norm given at construction (`norm=`), if any.
    pub norm: Option<Expr>,
}

/// An operand of [`Context::quaternion_mul`]: SymPy's `_generic_mul`
/// takes either kind.
#[derive(Clone, Debug)]
pub enum Operand {
    Scalar(Expr),
    Quat(Quaternion),
}

fn value_error(m: &str) -> Error {
    Error::InvalidArgument(m.to_string())
}

impl Quaternion {
    /// `q.args`.
    pub fn args(&self) -> [Expr; 4] {
        [
            self.a.clone(),
            self.b.clone(),
            self.c.clone(),
            self.d.clone(),
        ]
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuaternionContext {
    /// `Quaternion(a, b, c, d, real_field, norm)`: ValueError for a
    /// non-commutative component or a norm that can't be the norm.
    fn quaternion(
        &self,
        args: [Expr; 4],
        real_field: bool,
        norm: Option<Expr>,
    ) -> Result<Quaternion>;
    /// `_check_norm(elements, norm)`.
    fn check_norm(&self, elements: &[Expr], norm: Option<&Expr>) -> Result<()>;
}

impl QuaternionContext for crate::Context {
    fn quaternion(
        &self,
        args: [Expr; 4],
        real_field: bool,
        norm: Option<Expr>,
    ) -> Result<Quaternion> {
        self.check_all(&args)?;
        if args
            .iter()
            .any(|e| ask(e, Fact::Commutative) == Some(false))
        {
            return Err(value_error("arguments have to be commutative"));
        }
        self.check_norm(&args, norm.as_ref())?;
        let [a, b, c, d] = args;
        Ok(Quaternion {
            a,
            b,
            c,
            d,
            real_field,
            norm,
        })
    }
    fn check_norm(&self, elements: &[Expr], norm: Option<&Expr>) -> Result<()> {
        let Some(norm) = norm else { return Ok(()) };
        if !is_number(norm) {
            return Ok(());
        }
        if ask(norm, Fact::Positive) == Some(false) {
            return Err(value_error("Input norm must be positive."));
        }
        let numerical = elements
            .iter()
            .all(|i| is_number(i) && ask(i, Fact::Real) == Some(true));
        if numerical {
            let two = self.int(2);
            let sum = self.op_sum(elements.iter().map(|i| self.pow_(i, &two)));
            if self.is_eq(&self.pow_(norm, &two), &sum) == Some(false) {
                return Err(value_error("Incompatible value for norm."));
            }
        }
        Ok(())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuaternionContextInternal {
    /// `Quaternion(a, b, c, d)` with the defaults.
    fn quat(&self, a: Expr, b: Expr, c: Expr, d: Expr) -> Result<Quaternion>;
    fn q_add(&self, a: &Expr, b: &Expr) -> Expr;
    fn q_sub(&self, a: &Expr, b: &Expr) -> Expr;
    fn q_mul(&self, a: &Expr, b: &Expr) -> Expr;
    fn q_div(&self, a: &Expr, b: &Expr) -> Expr;
    fn q_pow(&self, a: &Expr, n: i64) -> Expr;
    fn q_sqrt(&self, a: &Expr) -> Expr;
    fn q_f(&self, f: Func, args: &[Expr]) -> Expr;
    /// `n * e` for a Python int `n`.
    fn q_imul(&self, n: i64, e: &Expr) -> Expr;
    /// `trigsimp(e)`.
    fn q_trigsimp(&self, e: &Expr) -> Result<Expr>;
}

impl QuaternionContextInternal for crate::Context {
    fn quat(&self, a: Expr, b: Expr, c: Expr, d: Expr) -> Result<Quaternion> {
        self.quaternion([a, b, c, d], true, None)
    }
    fn q_add(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_add(a, b)
    }
    fn q_sub(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_sub(a, b)
    }
    fn q_mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_mul(a, b)
    }
    fn q_div(&self, a: &Expr, b: &Expr) -> Expr {
        self.op_div(a, b)
    }
    fn q_pow(&self, a: &Expr, n: i64) -> Expr {
        self.pow_(a, &self.int(n))
    }
    fn q_sqrt(&self, a: &Expr) -> Expr {
        self.pow_(a, &self.rat(1.into(), 2.into()))
    }
    fn q_f(&self, f: Func, args: &[Expr]) -> Expr {
        self.func_(f, args.to_vec())
    }
    fn q_imul(&self, n: i64, e: &Expr) -> Expr {
        self.op_mul(&self.int(n), e)
    }
    fn q_trigsimp(&self, e: &Expr) -> Result<Expr> {
        self.trigsimp_(e, "matching", false)
    }
}
