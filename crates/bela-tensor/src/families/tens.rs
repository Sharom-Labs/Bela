//! Family `TENS`: `sympy.tensor.tensor` and `sympy.tensor.toperators`.
use crate::assume::Fact;
use crate::build::matching::Repl;
use crate::ext::{ExtFamily, ExtHead, families::TENS, flags::*};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::rewrite::Target;
use crate::{Compound, Context, Expr, Result};

use super::super::tens::{self, T, TensClass};

/// The static flags of a class's head (see `crate::ext::flags`).
const fn flags(c: TensClass) -> u32 {
    // Every class has its own `doit`, `_eval_subs` and `matches`; none has a
    // commutativity derived from its arguments.
    let common = DOIT | SUBS | MATCHES | REWRITE | FIXED_COMMUTATIVITY | MAYBE_NC;
    match c {
        // `TensExpr`s: `Add` and `Mul` with one become `TensAdd`, `TensMul`.
        T::Tensor
        | T::WildTensor
        | T::TensMul
        | T::TensAdd
        | T::TensorElement
        | T::PartialDerivative => common | ADD_POSTPROCESS | MUL_POSTPROCESS,
        T::TensorIndexType
        | T::TensorIndex
        | T::WildTensorIndex
        | T::TensorSymmetry
        | T::TensorType
        | T::TensorHead
        | T::WildTensorHead
        | T::WildTensExpr => common | BASIC,
    }
}

impl TensClass {
    /// The class's `Compound` head.
    pub const fn head(self) -> Compound {
        Compound::Ext(ExtHead::new(TENS, self as u16, flags(self)))
    }

    /// The class of a head of this family.
    #[inline]
    pub fn of(k: Compound) -> Option<TensClass> {
        match k {
            Compound::Ext(h) if h.family == TENS => {
                TensClass::ALL.get(usize::from(h.index)).copied()
            }
            _ => None,
        }
    }
}

fn class(h: ExtHead) -> TensClass {
    TensClass::ALL[usize::from(h.index)]
}

pub(crate) struct TensFamily;

impl ExtFamily for TensFamily {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }

    fn module(&self, h: ExtHead) -> Option<&'static str> {
        Some(class(h).module())
    }

    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        tens::rebuild(cx, class(h), args)
    }

    /// A tensor class's own `doit`, its arguments done.
    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        Some(tens::doit_node(&cx.rebuild_raw(e.node(), args)))
    }

    fn subs(
        &self,
        _cx: &Context,
        e: &Expr,
        old: &Expr,
        new: &Expr,
    ) -> Option<Result<Option<Expr>>> {
        Some(tens::eval_subs(e, old, new))
    }

    /// Tensor expressions, heads and types don't commute (`is_commutative =
    /// False`); the others have no facts.
    fn facts(&self, h: ExtHead) -> Option<&'static [(Fact, bool)]> {
        let c = class(h);
        Some(
            if c.is_expr() || matches!(c, T::TensorHead | T::WildTensorHead | T::TensorType) {
                &[(Fact::Commutative, false)]
            } else {
                &[]
            },
        )
    }

    fn matches(
        &self,
        pat: &Expr,
        expr: &Expr,
        repl: &Repl,
        old: bool,
    ) -> Option<Result<Option<Repl>>> {
        Some(tens::matching::matches(pat, expr, repl, old))
    }

    /// `_eval_rewrite_as_Indexed`.
    fn rewrite(&self, e: &Expr, target: Target, args: &[Expr]) -> Option<Result<Option<Expr>>> {
        (target == Target::Indexed).then(|| tens::rewrite_as_indexed(e, args))
    }

    /// `Add.flatten` adds a tensor expression to the coefficient.
    fn postprocess_add(&self, cx: &Context, args: Vec<Expr>) -> Result<Expr> {
        tens::post_add(cx, args)
    }

    /// The constructor postprocessor of `TensExpr`: a `TensMul`.
    fn postprocess_mul(&self, cx: &Context, args: Vec<Expr>) -> Result<Expr> {
        tens::mul::new(cx, args)
    }

    fn mro(&self, h: ExtHead) -> Option<Vec<&'static str>> {
        let c = class(h);
        Some(match c {
            T::WildTensorHead => vec!["WildTensorHead", "TensorHead", "Basic"],
            T::WildTensorIndex => vec!["WildTensorIndex", "TensorIndex", "Basic"],
            T::WildTensor => vec!["WildTensor", "Tensor", "TensExpr", "Expr", "Basic"],
            T::TensAdd | T::TensMul => vec![c.name(), "TensExpr", "Expr", "AssocOp", "Basic"],
            _ if c.is_expr() => vec![c.name(), "TensExpr", "Expr", "Basic"],
            _ => vec![c.name(), "Basic"],
        })
    }
}
