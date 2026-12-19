//! `SetExpr._eval_func(cls)` for the functions whose `eval` takes a
//! `SetExpr` (`exp`, `log`, `sin` and `cos`), and `_set_function` with a
//! function class (`sympy/sets/handlers/functions.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func};
use crate::set_node::set_kind;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SetexprFunctionsContext {
    /// `se._eval_func(f)` for a function class `f`.
    fn sets_setexpr_eval_class(&self, se: &Expr, f: Func) -> Result<Expr>;
}

impl SetexprFunctionsContext for crate::Context {
    fn sets_setexpr_eval_class(&self, se: &Expr, f: Func) -> Result<Expr> {
        crate::install();
        self.check(se)?;
        let s = &se.args()[0];
        match self.set_function_class(f, s) {
            Ok(Some(r)) => self.setexpr_new(&r),
            Ok(None) => self
                .func_lambda(f)
                .and_then(|l| self.imageset_new(&l, vec![s.clone()]))
                .and_then(|i| self.setexpr_new(&i)),
            Err(e) => Err(e),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SetexprFunctionsContextInternal {
    /// `Lambda(_x, f(_x))` with `_x = Symbol('x')`.
    fn func_lambda(&self, f: Func) -> Result<Expr>;
    /// `imageset(f, s)` for a function class `f`, which first makes it a
    /// `Lambda` (refusing functions of several arities, as `log`).
    fn imageset_of_class(&self, f: Func, s: &Expr) -> Result<Expr>;
    /// `_set_function(f, x)` for a function class `f`.
    fn set_function_class(&self, f: Func, x: &Expr) -> Result<Option<Expr>>;
}

impl SetexprFunctionsContextInternal for crate::Context {
    fn func_lambda(&self, f: Func) -> Result<Expr> {
        let x = self.symbol("x");
        let body = self.func(f, std::slice::from_ref(&x))?;
        self.lambda1(&x, &body)
    }
    fn imageset_of_class(&self, f: Func, s: &Expr) -> Result<Expr> {
        if f == Func::Log {
            return Err(Error::NotImplemented(
                "\nThis function can take more than 1 arg but the potentially complicated\n\
                 set input has not been analyzed at this point to know its dimensions.\nTODO"
                    .into(),
            ));
        }
        let l = self.func_lambda(f)?;
        self.imageset(&l, vec![s.clone()])
    }
    fn set_function_class(&self, f: Func, x: &Expr) -> Result<Option<Expr>> {
        use Compound as K;
        match set_kind(x) {
            Some(K::FiniteSet) => {
                let v = self
                    .elements(x)
                    .iter()
                    .map(|e| self.func(f, std::slice::from_ref(e)))
                    .collect::<Result<Vec<_>>>()?;
                self.finite_set(v, true).map(Some)
            }
            // The handlers that read `f.expr`, which a class doesn't have.
            Some(K::Reals | K::Range | K::Integers | K::Naturals | K::Naturals0) => {
                Err(Error::Attribute(format!(
                    "type object '{}' has no attribute 'expr'",
                    f.name()
                )))
            }
            Some(K::Interval) => {
                let iv = self.iv(x).expect("interval");
                if matches!(f, Func::Exp | Func::Log) {
                    let g = |e: &Expr| self.func(f, std::slice::from_ref(e));
                    return self
                        .ivl(&g(&iv.start)?, &g(&iv.end)?, iv.lo, iv.ro)
                        .map(Some);
                }
                let l = self.func_lambda(f)?;
                self.imageset_new(&l, vec![x.clone()]).map(Some)
            }
            Some(K::Union) => {
                let parts = x
                    .args()
                    .iter()
                    .map(|a| self.imageset_of_class(f, a))
                    .collect::<Result<Vec<_>>>()?;
                self.set_union(parts, true).map(Some)
            }
            Some(K::Intersection) => {
                // is_function_invertible_in_set: exp and log always are,
                // sin and cos aren't known to be.
                if matches!(f, Func::Exp | Func::Log) {
                    let parts = x
                        .args()
                        .iter()
                        .map(|a| self.imageset_of_class(f, a))
                        .collect::<Result<Vec<_>>>()?;
                    return self.set_intersection(parts, true).map(Some);
                }
                let l = self.func_lambda(f)?;
                self.imageset_new(&l, vec![x.clone()]).map(Some)
            }
            Some(K::EmptySet) => Ok(Some(x.clone())),
            _ => {
                let l = self.func_lambda(f)?;
                self.imageset_new(&l, vec![x.clone()]).map(Some)
            }
        }
    }
}
