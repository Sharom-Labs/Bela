//! Fallible elimination policy. Predicate objects retain identity, equality and
//! truth semantics separately: SymPy intentionally uses all three.
use super::{MatrixError, ZeroTest};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr};

pub trait EliminationPolicy {
    type Value;
    type Error: From<MatrixError>;
    fn test(&mut self, x: &Expr) -> Result<Self::Value, Self::Error>;
    /// Whether the caller gave the test, so that it has a say also where the
    /// answer is known without it.
    fn is_given(&self) -> bool {
        true
    }
    fn truth(&self, v: &Self::Value) -> Result<bool, Self::Error>;
    fn eq(&self, v: &Self::Value, b: bool) -> Result<bool, Self::Error>;
    fn unknown(&self, v: &Self::Value) -> bool;
    fn eq_none(&self, v: &Self::Value) -> Result<bool, Self::Error> {
        Ok(self.unknown(v))
    }
    fn known(&self, v: &Self::Value) -> Result<bool, Self::Error> {
        Ok(self.eq(v, true)? || self.eq(v, false)?)
    }
    fn false_identity(&self, v: &Self::Value) -> bool;
    fn simplify(&mut self, x: &Expr) -> Result<Expr, Self::Error>;
    fn simplify_changed(&mut self, x: &Expr) -> Result<(Expr, bool), Self::Error> {
        let v = self.simplify(x)?;
        let changed = v != *x;
        Ok((v, changed))
    }
}

pub struct NativeElimination<'a> {
    pub context: &'a Context,
    pub zero: ZeroTest,
}
impl EliminationPolicy for NativeElimination<'_> {
    type Value = Option<bool>;
    type Error = MatrixError;
    fn test(&mut self, x: &Expr) -> Result<Self::Value, Self::Error> {
        Ok(self.context.zero_test(self.zero, x))
    }
    fn is_given(&self) -> bool {
        false
    }
    fn truth(&self, v: &Self::Value) -> Result<bool, Self::Error> {
        Ok(*v == Some(true))
    }
    fn eq(&self, v: &Self::Value, b: bool) -> Result<bool, Self::Error> {
        Ok(*v == Some(b))
    }
    fn unknown(&self, v: &Self::Value) -> bool {
        v.is_none()
    }
    fn false_identity(&self, v: &Self::Value) -> bool {
        *v == Some(false)
    }
    fn simplify(&mut self, x: &Expr) -> Result<Expr, Self::Error> {
        self.context.matrix_pivot_simplify(x)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolicyContext {
    /// Scalar simplification currently descends into matrix-valued arguments
    /// of MatrixElement. Mask these scalar atoms locally, using fresh Dummies
    /// so no user parameter can be captured. No MatrixExpr rules are changed.
    fn matrix_pivot_simplify(&self, x: &Expr) -> Result<Expr, MatrixError>;
}

impl PolicyContext for crate::Context {
    fn matrix_pivot_simplify(&self, x: &Expr) -> Result<Expr, MatrixError> {
        let (masked, back) = self.matrix_mask_elements(x)?;
        let v = self.simplify(&masked, Default::default())?;
        Ok(crate::subs::xreplace(&[v], &back)?.remove(0))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolicyContextInternal {
    fn matrix_mask_elements(
        &self,
        x: &Expr,
    ) -> Result<(Expr, crate::hash::ExprMap<Expr>), MatrixError>;
}

impl PolicyContextInternal for crate::Context {
    fn matrix_mask_elements(
        &self,
        x: &Expr,
    ) -> Result<(Expr, crate::hash::ExprMap<Expr>), MatrixError> {
        use crate::expr::{Compound, Node};
        let mut forward = crate::hash::ExprMap::default();
        let mut back = crate::hash::ExprMap::default();
        for e in crate::traverse::post_order(std::slice::from_ref(x)) {
            if matches!(
                e.node(),
                Node::Compound(Compound::Ext(h), _) if crate::ext::family(h.family).is_pivot_atom(*h)
            ) {
                let dummy = self.dummy(Some("pivot"), &[], None)?;
                forward.insert(e.clone(), dummy.clone());
                back.insert(dummy, e);
            }
        }
        let v = crate::subs::xreplace(std::slice::from_ref(x), &forward)?.remove(0);
        Ok((v, back))
    }
}
