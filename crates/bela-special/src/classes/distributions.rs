use crate::assume::facts;
use crate::build::func::raise_eval;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DistributionsContextInternal {
    /// `Heaviside.eval(arg, H0)`.
    fn eval_heaviside(&self, arg: &Expr, h0: &Expr) -> Option<Expr>;
    /// `DiracDelta.eval(arg, k=0)`.
    fn eval_diracdelta(&self, arg: &Expr, k: Option<&Expr>) -> Option<Expr>;
}

impl DistributionsContextInternal for crate::Context {
    fn eval_heaviside(&self, arg: &Expr, h0: &Expr) -> Option<Expr> {
        let f = facts(arg);
        if f.extended_negative() == Some(true) {
            return Some(self.zero());
        }
        if f.extended_positive() == Some(true) {
            return Some(self.one());
        }
        if f.zero() == Some(true) {
            return Some(h0.clone());
        }
        if matches!(arg.node(), Node::Special(Special::NaN)) {
            return Some(arg.clone());
        }
        let im = self.im_(arg);
        if facts(&im).zero() == Some(false) {
            raise_eval(crate::Error::InvalidArgument(format!(
                "Function defined only for Real Values. Complex part: {}  found in {} .",
                crate::display::to_str(&im),
                crate::display::to_str(arg)
            )));
        }
        None
    }
    fn eval_diracdelta(&self, arg: &Expr, k: Option<&Expr>) -> Option<Expr> {
        let zero = self.zero();
        let k = k.unwrap_or(&zero);
        let kn = match k.as_number() {
            Some(Number::Integer(n)) if !n.is_negative() => n.clone(),
            _ => {
                raise_eval(crate::Error::InvalidArgument(format!(
                    "Error: the second argument of DiracDelta must be             \
                     a non-negative integer, {} given instead.",
                    crate::display::to_str(k)
                )));
                return None;
            }
        };
        if matches!(arg.node(), Node::Special(Special::NaN)) {
            return Some(arg.clone());
        }
        if facts(arg).nonzero() == Some(true) {
            return Some(self.zero());
        }
        let im = self.im_(arg);
        if facts(&im).zero() == Some(false) {
            raise_eval(crate::Error::InvalidArgument(format!(
                "\nFunction defined only for Real Values. Complex part: {}  found in {} .",
                crate::display::to_str(&im),
                crate::display::to_str(arg)
            )));
            return None;
        }
        // `c, nc = arg.args_cnc()`; a leading -1 comes out.
        // `args_cnc` splits a negative number in front into -1 and its
        // negation (`-oo` itself is `-1, oo`).
        let leading_minus = {
            let first = match arg.node() {
                Node::Mul(_) => crate::order::sympy_args(arg)[0].clone(),
                _ => arg.clone(),
            };
            crate::build::numeric_construction::is_number_class(&first)
                && facts(&first).extended_negative() == Some(true)
        };
        if leading_minus {
            let neg = self.neg_(arg);
            if !kn.is_even() {
                return Some(self.neg_(&self.func_(Func::DiracDelta, vec![neg, k.clone()])));
            }
            return Some(if kn.is_zero() {
                self.func_(Func::DiracDelta, vec![neg])
            } else {
                self.func_(Func::DiracDelta, vec![neg, k.clone()])
            });
        }
        if kn.is_zero() {
            // `cls(arg, evaluate=False)`: the one-argument form.
            return Some(self.intern(Node::Func(Func::DiracDelta, vec![arg.clone()].into())));
        }
        None
    }
}
