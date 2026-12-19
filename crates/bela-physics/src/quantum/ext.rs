//! The quantum classes' hooks for the kernel's generic operations
//! (`crate::ext::opaque`): constructor postprocessors, `_eval_power`,
//! involutions, `doit`, `kind`, `Tr`'s equality key and native constructors.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QInfo, QRole};
use crate::ext::{OpaqueExt, opaque_flags};
use crate::kind::Kind;
use crate::opaque::OpaqueClass;
use crate::{Context, Expr, Result};

pub(crate) struct Quantum;

pub(crate) static QUANTUM: Quantum = Quantum;

/// The kernel flags of a registered class.
pub(crate) fn flags(i: &QInfo) -> u32 {
    let mut f = 0;
    if i.is(QRole::StateBase) || i.is(QRole::TensorProduct) || i.is(QRole::Operator) {
        f |= opaque_flags::POSTPROCESS_MUL;
    }
    if i.is(QRole::StateBase) || i.is(QRole::TensorProduct) {
        f |= opaque_flags::POSTPROCESS_POW;
    }
    if i.is(QRole::Wavefunction) {
        f |= opaque_flags::SELF_TRANSPOSE | opaque_flags::FUNCTION;
    }
    if i.is(QRole::Wavefunction) || i.is(QRole::DifferentialOperator) {
        f |= opaque_flags::DERIVATIVE;
    }
    if !i.defines("__new__") {
        f |= opaque_flags::NATIVE_NEW;
    }
    f
}

impl OpaqueExt for Quantum {
    fn postprocess_mul(&self, cx: &Context, mul: &Expr) -> Result<Expr> {
        cx.q_postprocess_mul(mul)
    }

    fn postprocess_pow(&self, cx: &Context, pow: &Expr) -> Result<Expr> {
        cx.q_postprocess_pow(pow)
    }

    fn power(&self, cx: &Context, base: &Expr, exp: &Expr) -> Option<Expr> {
        cx.q_eval_power(base, exp)
    }

    fn conjugate(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        cx.q_eval_conjugate(e)
    }

    fn adjoint(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        cx.q_eval_adjoint(e)
    }

    fn derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Option<Result<Expr>> {
        cx.q_eval_derivative(e, s)
    }

    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
        cx.q_doit_node(e, args)
    }

    fn kind(&self, e: &Expr) -> Option<Kind> {
        super::transforms::node_kind(e)
    }

    fn eq_key(&self, cx: &Context, class: &OpaqueClass, args: &[Expr]) -> Option<Option<Expr>> {
        super::trace::tr_eq_key(cx, class, args)
    }

    fn construct(&self, cx: &Context, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr> {
        cx.q_new(class, args)
    }
}
