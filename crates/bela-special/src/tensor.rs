//! `LeviCivita` (`sympy/functions/special/tensor_functions.py`;
//! `KroneckerDelta` is `build/kronecker.rs`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Expr, Func, Node};
use crate::number::Number;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TensorContext {
    /// `LeviCivita(*args).doit()`.
    fn levicivita_doit(&self, e: &Expr) -> crate::Result<Expr>;
}

impl TensorContext for crate::Context {
    fn levicivita_doit(&self, e: &Expr) -> crate::Result<Expr> {
        self.check(e)?;
        match e.node() {
            Node::Func(Func::LeviCivita, a) => Ok(self.levicivita_value(a)),
            _ => Err(crate::Error::InvalidArgument("not a LeviCivita".into())),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TensorContextInternal {
    /// `LeviCivita.eval(*args)`: the symbol of integer indices, and 0 for
    /// a repeated index.
    fn eval_levicivita(&self, args: &[Expr]) -> Option<Expr>;
    /// `eval_levicivita(*args)`: `prod(prod(args[j] - args[i] for j > i)
    /// / factorial(i) for i)`.
    fn levicivita_value(&self, args: &[Expr]) -> Expr;
}

impl TensorContextInternal for crate::Context {
    fn eval_levicivita(&self, args: &[Expr]) -> Option<Expr> {
        if args
            .iter()
            .all(|a| matches!(a.as_number(), Some(Number::Integer(_))))
        {
            return Some(self.levicivita_value(args));
        }
        let dup = args
            .iter()
            .enumerate()
            .any(|(i, a)| args[i + 1..].contains(a));
        dup.then(|| self.zero())
    }
    fn levicivita_value(&self, args: &[Expr]) -> Expr {
        let n = args.len();
        let mut terms = Vec::with_capacity(n);
        for i in 0..n {
            let inner: Vec<Expr> = (i + 1..n).map(|j| self.sub_(&args[j], &args[i])).collect();
            let f = self.func_(Func::Factorial, vec![self.int_(i as i64)]);
            terms.push(self.div_(&self.mul_(inner), &f));
        }
        self.mul_(terms)
    }
}
