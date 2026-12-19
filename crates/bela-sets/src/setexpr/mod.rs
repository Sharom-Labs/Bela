//! `SetExpr(set)` (`sympy/sets/setexpr.py`): an expression that takes the
//! values of a set, with the set arithmetic of `sympy/sets/sets.py`
//! (`set_add`, `set_sub`, `set_mul`, `set_div`, `set_pow` through
//! `_apply_operation`) and `set_function` for the elementary functions
//! (`sympy/sets/handlers/functions.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod arith;
pub mod functions;
pub mod power;

use super::{is_false, is_finiteset, is_set, is_true, set_kind};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

/// The binary set operations of `sympy/sets/handlers/{add,mul,power}.py`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

impl SetOp {
    /// The operation by its name (`"add"`, `"sub"`, `"mul"`, `"div"`,
    /// `"pow"`).
    pub fn from_name(name: &str) -> Option<SetOp> {
        Some(match name {
            "add" => SetOp::Add,
            "sub" => SetOp::Sub,
            "mul" => SetOp::Mul,
            "div" => SetOp::Div,
            "pow" => SetOp::Pow,
            _ => return None,
        })
    }

    /// Whether `_apply_operation` tries the operands both ways.
    fn commutative(self) -> bool {
        matches!(self, SetOp::Add | SetOp::Mul)
    }
}

/// Whether `e` is a `SetExpr`.
pub use crate::set_node::is_setexpr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SetexprContext {
    /// `SetExpr(set)`.
    fn setexpr_new(&self, set: &Expr) -> Result<Expr>;
    /// `_setexpr_apply_operation(op, x, y)`: `SetExpr(op(x, y))` with each
    /// `SetExpr` operand replaced by its set.
    fn setexpr_apply(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `set_add(x, y)`, ... : `_apply_operation(op, x, y, commutative)`.
    fn set_operation(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `SetExpr._eval_func(f)` for a `Lambda` `f`.
    fn setexpr_eval_lambda(&self, se: &Expr, f: &Expr) -> Result<Expr>;
}

impl SetexprContext for crate::Context {
    fn setexpr_new(&self, set: &Expr) -> Result<Expr> {
        crate::install();
        self.check(set)?;
        Ok(self.intern(Node::Compound(Compound::SetExpr, vec![set.clone()].into())))
    }
    fn setexpr_apply(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([x, y])?;
        let unwrap = |e: &Expr| {
            if is_setexpr(e) {
                e.args()[0].clone()
            } else {
                e.clone()
            }
        };
        let out = self.set_operation(op, &unwrap(x), &unwrap(y))?;
        self.setexpr_new(&out)
    }
    fn set_operation(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Expr> {
        crate::install();
        let mut out = self.handle_finite_sets_op(op, x, y)?;
        if out.is_none() {
            out = self.set_op_dispatch(op, x, y)?;
        }
        if out.is_none() && op.commutative() {
            out = self.set_op_dispatch(op, y, x)?;
        }
        if let Some(o) = out {
            return Ok(o);
        }
        let d = self.dummy(Some("d"), &[], None)?;
        match (is_set(x), is_set(y)) {
            (true, false) => {
                let body = self.set_op_value(op, &d, y)?;
                self.imageset_doit_of(&self.lambda1(&d, &body)?, x)
            }
            (false, true) => {
                let body = self.set_op_value(op, x, &d)?;
                self.imageset_doit_of(&self.lambda1(&d, &body)?, y)
            }
            _ => {
                let (sx, sy) = (self.symbol("x"), self.symbol("y"));
                let body = self.set_op_value(op, &sx, &sy)?;
                let lam = self.lambda_new(&self.tuple_(vec![sx, sy]), &body)?;
                self.imageset_new(&lam, vec![x.clone(), y.clone()])
            }
        }
    }
    fn setexpr_eval_lambda(&self, se: &Expr, f: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([se, f])?;
        let s = &se.args()[0];
        match self.set_function(f, s)? {
            Some(r) => self.setexpr_new(&r),
            None => self.setexpr_new(&self.imageset_new(f, vec![s.clone()])?),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SetexprContextInternal {
    /// `op(a, b)` of the dispatcher when the result must be a value: the
    /// body of the `Lambda` built from it.
    fn set_op_value(&self, op: SetOp, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `ImageSet(lamda, s).doit()`.
    fn imageset_doit_of(&self, lamda: &Expr, s: &Expr) -> Result<Expr>;
    /// `_handle_finite_sets(op, x, y, commutative)`.
    fn handle_finite_sets_op(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
    /// `op(i, j)` for two elements of finite sets; `FiniteSet(None)`
    /// raises in SymPy's sympify.
    fn set_op_dispatch_value(&self, op: SetOp, a: &Expr, b: &Expr) -> Result<Expr>;
    /// The dispatcher `_set_add`, `_set_sub`, `_set_mul`, `_set_div` or
    /// `_set_pow` on the operands' classes.
    fn set_op_dispatch(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Option<Expr>>;
    /// `bool(a <op> b)` as Python takes a SymPy comparison: a `TypeError`
    /// for `nan`, or when the relation stays undecided.
    fn py_truth(&self, k: Compound, a: &Expr, b: &Expr) -> Result<bool>;
}

impl SetexprContextInternal for crate::Context {
    fn set_op_value(&self, op: SetOp, a: &Expr, b: &Expr) -> Result<Expr> {
        Ok(match self.set_op_dispatch(op, a, b)? {
            Some(v) => v,
            // `Lambda(d, None)` raises in SymPy's sympify.
            None => {
                return Err(crate::error::Error::Type(
                    "Lambda body must be an expression, not None".into(),
                ));
            }
        })
    }
    fn imageset_doit_of(&self, lamda: &Expr, s: &Expr) -> Result<Expr> {
        let r = self.imageset_new(lamda, vec![s.clone()])?;
        if set_kind(&r) == Some(Compound::ImageSet) {
            self.imageset_doit(&r)
        } else {
            Ok(r)
        }
    }
    fn handle_finite_sets_op(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        match (is_finiteset(x), is_finiteset(y)) {
            (true, true) => {
                let mut v = vec![];
                for i in self.elements(x) {
                    for j in self.elements(y) {
                        v.push(self.set_op_dispatch_value(op, i, j)?);
                    }
                }
                self.finite_set(v, true).map(Some)
            }
            (true, false) | (false, true) => {
                let (fs, other) = if is_finiteset(x) { (x, y) } else { (y, x) };
                let sets = self
                    .elements(fs)
                    .iter()
                    .map(|i| self.set_operation(op, other, i))
                    .collect::<Result<Vec<_>>>()?;
                self.set_union(sets, true).map(Some)
            }
            (false, false) => Ok(None),
        }
    }
    fn set_op_dispatch_value(&self, op: SetOp, a: &Expr, b: &Expr) -> Result<Expr> {
        self.set_op_dispatch(op, a, b)?.ok_or_else(|| {
            crate::error::Error::Type("FiniteSet element must be an expression, not None".into())
        })
    }
    fn set_op_dispatch(&self, op: SetOp, x: &Expr, y: &Expr) -> Result<Option<Expr>> {
        crate::install();
        match op {
            SetOp::Add => self.set_add_handler(x, y),
            SetOp::Sub => self.set_sub_handler(x, y),
            SetOp::Mul => self.set_mul_handler(x, y),
            SetOp::Div => self.set_div_handler(x, y),
            SetOp::Pow => self.set_pow_handler(x, y),
        }
    }
    fn py_truth(&self, k: Compound, a: &Expr, b: &Expr) -> Result<bool> {
        let nan = |e: &Expr| matches!(e.node(), Node::Special(crate::expr::Special::NaN));
        if nan(a) || nan(b) {
            return Err(Error::Type("Invalid NaN comparison".into()));
        }
        let r = self.relational(k, a, b)?;
        if is_true(&r) {
            Ok(true)
        } else if is_false(&r) {
            Ok(false)
        } else {
            Err(Error::Type(format!(
                "cannot determine truth value of Relational: {}",
                crate::display::to_str(&r)
            )))
        }
    }
}
