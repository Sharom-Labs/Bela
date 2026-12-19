//! The Python operators `+`, `-`, `*`, `/` and unary `-` with vectors and
//! dyadics, as SymPy dispatches them: the operand with the higher
//! `_op_priority` (vectors 12, dyadics 13, their zeros a tenth more,
//! other expressions 10) handles the operation with its own method.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::{
    Family, family, is_numeric_zero, is_zero_of, priority, type_error, value_error,
};
use crate::error::Result;
use crate::expr::Expr;

/// A binary operator of Python.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub fn from_name(name: &str) -> Option<Op> {
        Some(match name {
            "add" => Op::Add,
            "sub" => Op::Sub,
            "mul" => Op::Mul,
            "truediv" => Op::Div,
            _ => return None,
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BasisArithContext {
    /// `x <op> y` as Python evaluates it.
    fn vec_py_op(&self, op: Op, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `x + y` as Python evaluates it.
    fn vec_py_add(&self, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `x - y` as Python evaluates it.
    fn vec_py_sub(&self, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `x * y` as Python evaluates it.
    fn vec_py_mul(&self, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `x / y` as Python evaluates it.
    fn vec_py_div(&self, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `-x` as Python evaluates it.
    fn vec_py_neg(&self, x: &Expr) -> Result<Expr>;
}

impl BasisArithContext for crate::Context {
    fn vec_py_op(&self, op: Op, x: &Expr, y: &Expr) -> Result<Expr> {
        if priority(y) > priority(x) {
            return self.basis_method(op, y, x, true);
        }
        if family(x).is_some() {
            return self.basis_method(op, x, y, false);
        }
        Ok(match op {
            Op::Add => self.add_(vec![x.clone(), y.clone()]),
            Op::Sub => self.sub_(x, y),
            Op::Mul => self.mul_(vec![x.clone(), y.clone()]),
            Op::Div => self.div_(x, y),
        })
    }
    fn vec_py_add(&self, x: &Expr, y: &Expr) -> Result<Expr> {
        self.vec_py_op(Op::Add, x, y)
    }
    fn vec_py_sub(&self, x: &Expr, y: &Expr) -> Result<Expr> {
        self.vec_py_op(Op::Sub, x, y)
    }
    fn vec_py_mul(&self, x: &Expr, y: &Expr) -> Result<Expr> {
        self.vec_py_op(Op::Mul, x, y)
    }
    fn vec_py_div(&self, x: &Expr, y: &Expr) -> Result<Expr> {
        self.vec_py_op(Op::Div, x, y)
    }
    fn vec_py_neg(&self, x: &Expr) -> Result<Expr> {
        match family(x) {
            _ if is_zero_of(x) => Ok(x.clone()),
            Some(fam) => self.basis_mul(fam, &[self.int(-1), x.clone()]),
            None => Ok(self.neg_(x)),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BasisArithContextInternal {
    /// `t0 + t1 + ...` as Python adds them up, left to right.
    fn vec_py_fold(&self, terms: Vec<Expr>) -> Result<Expr>;
    /// `me.__op__(other)`, or with `reflected` `me.__rop__(other)` (that
    /// is, `other <op> me`), for a vector or dyadic `me`.
    fn basis_method(&self, op: Op, me: &Expr, other: &Expr, reflected: bool) -> Result<Expr>;
    /// `_div_helper(one, other)`: `one / other`.
    fn div_helper(&self, fam: Family, one: &Expr, other: &Expr) -> Result<Expr>;
}

impl BasisArithContextInternal for crate::Context {
    fn vec_py_fold(&self, terms: Vec<Expr>) -> Result<Expr> {
        let mut it = terms.into_iter();
        let mut acc = it.next().unwrap_or_else(|| self.zero());
        for t in it {
            acc = self.vec_py_add(&acc, &t)?;
        }
        Ok(acc)
    }
    fn basis_method(&self, op: Op, me: &Expr, other: &Expr, reflected: bool) -> Result<Expr> {
        let fam = family(me).expect("a vector or dyadic");
        let same = family(other) == Some(fam);
        if is_zero_of(me) {
            // BasisDependentZero's methods.
            let (word, value) = match (op, reflected) {
                (Op::Add, _) => ("addition", other.clone()),
                (Op::Sub, false) => ("subtraction", self.vec_py_neg(other)?),
                (Op::Sub, true) => ("subtraction", other.clone()),
                _ => ("", other.clone()),
            };
            if !word.is_empty() {
                if same {
                    return Ok(value);
                }
                return Err(type_error(format!("Invalid argument types for {word}")));
            }
        }
        match (op, reflected) {
            (Op::Add, false) => self.basis_add(fam, &[me.clone(), other.clone()]),
            (Op::Add, true) => self.basis_add(fam, &[other.clone(), me.clone()]),
            (Op::Sub, false) => self.basis_add(fam, &[me.clone(), self.vec_py_neg(other)?]),
            (Op::Sub, true) => self.basis_add(fam, &[other.clone(), self.vec_py_neg(me)?]),
            (Op::Mul, false) => self.basis_mul(fam, &[me.clone(), other.clone()]),
            (Op::Mul, true) => self.basis_mul(fam, &[other.clone(), me.clone()]),
            (Op::Div, false) => self.div_helper(fam, me, other),
            (Op::Div, true) => Err(type_error("Invalid divisor for division")),
        }
    }
    fn div_helper(&self, fam: Family, one: &Expr, other: &Expr) -> Result<Expr> {
        if family(other) == Some(fam) {
            return Err(type_error(format!("Cannot divide two {}", fam.name())));
        }
        if fam == Family::Vector && is_numeric_zero(other) && other.is_zero() {
            return Err(value_error("Cannot divide a vector by zero"));
        }
        let inv = self.pow_(other, &self.int(-1));
        self.basis_mul(fam, &[one.clone(), inv])
    }
}
