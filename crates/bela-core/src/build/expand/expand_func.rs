//! `expand_func`: the `func` hint of `expand`, which calls each class's
//! `_eval_expand_func`. Among bela's classes those are `gamma`,
//! `polygamma`, `loggamma`, `binomial`, `beta`, `zeta` and the constants
//! `GoldenRatio` and `TribonacciConstant` (SymPy 1.14).

use crate::expr::{Context, Expr, Node, Special};
use crate::number::Integer;
use crate::order::sympy_args;

impl Context {
    /// `expand_func(e, deep)`: `Expr._expand_hint(e, '_eval_expand_func')`.
    pub fn expand_func(&self, e: &Expr, deep: bool) -> crate::Result<Expr> {
        self.check(e)?;
        let expanded = if !deep {
            self.expand_func_method(e).unwrap_or_else(|| e.clone())
        } else {
            let mut memo = crate::hash::ExprMap::default();
            self.expand_func_rec(e, &mut memo).0
        };
        match super::take_deferred_error() {
            Some(error) => Err(error),
            None => Ok(expanded),
        }
    }

    fn expand_func_rec(
        &self,
        e: &Expr,
        memo: &mut crate::hash::ExprMap<(Expr, bool)>,
    ) -> (Expr, bool) {
        if let Some(r) = memo.get(e) {
            return r.clone();
        }
        let mut hit = false;
        let mut expr = e.clone();
        if !e.args().is_empty() {
            let mut sargs = Vec::with_capacity(e.args().len());
            for a in sympy_args(e) {
                let (na, h) = self.expand_func_rec(&a, memo);
                hit |= h;
                sargs.push(na);
            }
            if hit {
                expr = self.rebuild_or_defer(e.node(), sargs);
            }
        }
        let result = match self.expand_func_method(&expr) {
            Some(new) if new != expr => (new, true),
            _ => (expr, hit),
        };
        memo.insert(e.clone(), result.clone());
        result
    }

    /// The class's `_eval_expand_func`, if it has one.
    fn expand_func_method(&self, e: &Expr) -> Option<Expr> {
        match e.node() {
            Node::Special(Special::GoldenRatio) => {
                // S.Half + S.Half*sqrt(5)
                let s5 = self.pow_(&self.int(5), &self.half());
                Some(self.add_(vec![self.half(), self.mul_(vec![self.half(), s5])]))
            }
            Node::Special(Special::TribonacciConstant) => {
                // (1 + cbrt(19 - 3*sqrt(33)) + cbrt(19 + 3*sqrt(33))) / 3
                let s33 = self.pow_(&self.int(33), &self.half());
                let t = self.mul_(vec![self.int(3), s33]);
                let third = self.rat(Integer::ONE, Integer::from(3));
                let a = self.pow_(&self.sub_(&self.int(19), &t), &third);
                let b = self.pow_(&self.add_(vec![self.int(19), t]), &third);
                let s = self.add_(vec![self.add_(vec![self.one(), a]), b]);
                Some(self.div_(&s, &self.int(3)))
            }
            Node::Func(f, a) if f.is_codegen_fn() => {
                crate::ext::codegen_functions::rules().expand_func(self, *f, a)
            }
            Node::Func(f, a) if f.is_special_fn() || f.is_function_payload() => {
                self.special_fn_expand_func(e, *f, a)
            }
            _ => None,
        }
    }
}
