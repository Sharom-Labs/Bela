//! Specialized rewrite recipes, owned by bela-special after apply.
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
use crate::order::sympy_args;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;
use crate::{Compound, Error, Expr, Func, Node, Result, Special};
use bela_core::rewrite::Target;
use bela_core::rewrite::support::log_arg;

pub mod cos_sqrt;
pub mod inverse;
pub mod trig;

/// `isinstance(e, (TrigonometricFunction, HyperbolicFunction))`.
fn is_trig_or_hyperbolic(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Func(
            Func::Sin
                | Func::Cos
                | Func::Tan
                | Func::Cot
                | Func::Sec
                | Func::Csc
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh
                | Func::Coth
                | Func::Sech
                | Func::Csch,
            _
        )
    )
}

/// `e.has(f)` for a function class.
fn has_func(e: &Expr, f: Func) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| matches!(x.node(), Node::Func(g, _) if *g == f))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RewriteRecipesContext {
    /// Subject-specific function rewrites; None is a genuine no-rule result.
    fn rewrite_subject_payload(&self, e: &Expr, args: &[Expr], t: Target) -> Result<Option<Expr>>;
}

impl RewriteRecipesContext for crate::Context {
    fn rewrite_subject_payload(&self, e: &Expr, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        match (e.node(), t) {
            (Node::Func(Func::Atan2, _), _) => return self.atan2_rule(args, t),
            _ => {}
        }
        let Node::Func(f, _) = e.node() else {
            return Ok(None);
        };
        let x = args[0].clone();
        if let Some(r) = self.trig_rule(e, *f, &x, t)? {
            return Ok(Some(r));
        }
        self.inverse_rule(*f, &x, t)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RewriteRecipesContextInternal {
    /// `pi*I/2`.
    fn rw_ipi_half(&self) -> Expr;
    /// `e.has(f)` for the result of a nested rewrite.
    fn rw_has(&self, e: &Expr, f: Func) -> bool;
    /// `ReciprocalTrigonometricFunction._rewrite_reciprocal` (and the
    /// hyperbolic one): the rule of the class of `g(self.args[0])` applied
    /// to the rewritten `x`, inverted, unless it gives back `g(x)`.
    fn rewrite_reciprocal(&self, e: &Expr, g: Func, x: &Expr, t: Target) -> Result<Option<Expr>>;
    /// The rules of `atan2(y, x)`.
    fn atan2_rule(&self, args: &[Expr], t: Target) -> Result<Option<Expr>>;
}

impl RewriteRecipesContextInternal for crate::Context {
    fn rw_ipi_half(&self) -> Expr {
        self.div_(
            &self.rw_mul(&self.special(Special::Pi), &self.imaginary_unit()),
            &self.int(2),
        )
    }
    fn rw_has(&self, e: &Expr, f: Func) -> bool {
        has_func(e, f)
    }
    fn rewrite_reciprocal(&self, e: &Expr, g: Func, x: &Expr, t: Target) -> Result<Option<Expr>> {
        let o = self.rw_func(g, &sympy_args(e)[0]);
        let Node::Func(..) = o.node() else {
            // SymPy raises AttributeError here.
            return Err(Error::Unsupported(format!(
                "rewriting {} in terms of {t:?}: the reciprocal {o} has no rule",
                crate::order::class_name(e)
            )));
        };
        match self.rewrite_rule(&o, std::slice::from_ref(x), t)? {
            Some(r) if r != self.rw_func(g, x) => Ok(Some(self.rw_recip(&r))),
            _ => Ok(None),
        }
    }
    fn atan2_rule(&self, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        let i = self.imaginary_unit();
        let pi = self.special(Special::Pi);
        let (y, x) = (&args[0], &args[1]);
        let r2 = self.rw_add(&self.rw_sq(x), &self.rw_sq(y));
        Ok(Some(match t {
            Target::Log => self.rw_mul(
                &self.neg_(&i),
                &self.rw_func(
                    Func::Log,
                    &self.div_(&self.rw_add(x, &self.rw_mul(&i, y)), &self.rw_sqrt(&r2)),
                ),
            ),
            Target::Atan => {
                let a = self.rw_mul(
                    &self.int(2),
                    &self.rw_func(
                        Func::Atan,
                        &self.div_(y, &self.rw_add(x, &self.rw_sqrt(&r2))),
                    ),
                );
                let zero = self.zero();
                let re_neg =
                    self.relational(Compound::StrictLessThan, &self.rw_func(Func::Re, x), &zero)?;
                let rewritten = self.rw_piecewise(
                    vec![
                        (a, self.relational(Compound::Unequality, y, &zero)?),
                        (pi, re_neg),
                        (
                            zero.clone(),
                            self.relational(Compound::Unequality, x, &zero)?,
                        ),
                        (self.nan(), self.boolean(true)),
                    ],
                    true,
                );
                match rewritten {
                    // The conditions fold over a nan branch of a coordinate
                    // (an atan2 rewritten inside it), which has no place in an
                    // order relation: leave the outer atan2 as it is.
                    Err(crate::Error::Type(_)) => return Ok(None),
                    rewritten => rewritten?,
                }
            }
            Target::Arg => {
                use crate::assume::{Fact, ask};
                if ask(x, Fact::ExtendedReal) == Some(true)
                    && ask(y, Fact::ExtendedReal) == Some(true)
                {
                    return Ok(Some(
                        self.rw_func(Func::Arg, &self.rw_add(x, &self.rw_mul(y, &i))),
                    ));
                }
                let n = self.rw_add(x, &self.rw_mul(&i, y));
                let a = self.rw_func(Func::Arg, &self.div_(&n, &self.rw_sqrt(&r2)));
                let q = self.div_(
                    &self.rw_func(Func::Abs, &n),
                    &self.rw_sqrt(&self.rw_func(Func::Abs, &r2)),
                );
                self.sub_(&a, &self.rw_mul(&i, &self.rw_func(Func::Log, &q)))
            }
            _ => return Ok(None),
        }))
    }
}
