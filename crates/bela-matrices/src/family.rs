//! The legacy Mat payload as family 79. Explicit layouts remain kernel data.
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use crate::ext::{ExtFamily, ExtHead, families::MAT, flags::*};
use crate::{Compound, Context, Expr, Func, Result};

use super::expressions::{self as me, MatClass};
use MatClass as M;

impl MatClass {
    pub const fn ext_head(self) -> ExtHead {
        if self as u16 == 0 || self as u16 == 1 {
            return ExtHead::new(MAT, self as u16, crate::matrix_node::EXPLICIT_FLAGS);
        }
        let mut flags = EXPR | FIXED_COMMUTATIVITY | DOIT | DERIVATIVE;
        if !self.is_scalar() {
            flags |= NOT_A_NUMBER | MAYBE_NC | POWER | ADD_POSTPROCESS | MUL_POSTPROCESS;
        }
        if matches!(self, M::MatrixSymbol | M::MatrixElement) {
            flags |= DIFF_VARIABLE;
        }
        ExtHead::new(MAT, self as u16, flags)
    }

    pub const fn head(self) -> Compound {
        Compound::Ext(self.ext_head())
    }

    pub fn of(head: Compound) -> Option<Self> {
        match head {
            Compound::Ext(h) if h.family == MAT => Self::ALL.get(usize::from(h.index)).copied(),
            _ => None,
        }
    }
}

fn class(h: ExtHead) -> MatClass {
    MatClass::ALL[usize::from(h.index)]
}

pub(super) struct MatrixFamily;
impl ExtFamily for MatrixFamily {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }
    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        me::new::rebuild(cx, class(h), args)
    }
    fn power(&self, cx: &Context, base: &Expr, exp: &Expr) -> Option<Result<Expr>> {
        Some(
            me::ops::binary(me::ops::Op::Pow, base, exp)
                .map(|result| result.unwrap_or_else(|| cx.raw_pow(base, exp))),
        )
    }
    fn postprocess_add(&self, cx: &Context, args: Vec<Expr>) -> Result<Expr> {
        me::ops::postprocess(cx, args, false)
    }
    fn postprocess_mul(&self, cx: &Context, args: Vec<Expr>) -> Result<Expr> {
        me::ops::postprocess(cx, args, true)
    }
    fn postprocess_priority(&self) -> u8 {
        1
    }
    fn facts(&self, h: ExtHead) -> Option<&'static [(crate::assume::Fact, bool)]> {
        use crate::assume::{Fact, class_defaults};
        let facts = class_defaults(class(h).name());
        if facts.iter().any(|(fact, _)| *fact == Fact::Commutative) {
            return Some(facts);
        }
        static FACTS: [std::sync::OnceLock<Vec<(Fact, bool)>>; MatClass::ALL.len()] =
            [const { std::sync::OnceLock::new() }; MatClass::ALL.len()];
        Some(FACTS[usize::from(h.index)].get_or_init(|| {
            let mut facts = facts.to_vec();
            facts.push((Fact::Commutative, class(h).is_scalar()));
            facts
        }))
    }
    fn is_matrix(&self, h: ExtHead) -> bool {
        class(h).is_matrix()
    }
    fn is_symbol_like(&self, h: ExtHead) -> bool {
        matches!(class(h), M::MatrixSymbol | M::MatrixElement)
    }
    fn is_add(&self, h: ExtHead) -> bool {
        class(h) == M::MatAdd
    }
    fn is_mul(&self, h: ExtHead) -> bool {
        class(h) == M::MatMul
    }
    fn class_key(&self, h: ExtHead) -> Option<(i64, i64)> {
        Some(class(h).class_key())
    }
    fn kind(&self, e: &Expr) -> Option<crate::kind::Kind> {
        Some(match me::class(e)? {
            M::Determinant => crate::kind::Kind::Number,
            c if c.is_matrix() => crate::kind::Kind::Matrix,
            _ => crate::kind::Kind::Undefined,
        })
    }
    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        me::is(e, M::MatrixSymbol).then(|| vec![e.clone()])
    }
    fn diff_wrt(&self, h: ExtHead) -> Option<bool> {
        Some(class(h).is_explicit() || self.is_symbol_like(h))
    }
    fn is_pivot_atom(&self, h: ExtHead) -> bool {
        class(h) == M::MatrixElement
    }
    fn token_class(&self, h: ExtHead) -> Option<crate::ext::ClassId> {
        // MatrixSolve is class 73 in the codegen owner's frozen ledger.
        // Keep this neutral: matrices must not depend on the codegen owner.
        (class(h) == M::MatrixSolve).then_some(crate::ext::ClassId {
            family: crate::ext::families::CODEGEN,
            index: 73,
        })
    }
    fn derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Option<Result<Expr>> {
        if me::is_explicit(e) {
            return self.elementwise(cx, e, &mut |entry| cx.diff1(entry, s));
        }
        match me::derivative::eval_derivative(e, s) {
            Ok(Some(value)) => Some(Ok(value)),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        }
    }
    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        let rebuilt = cx.rebuild_raw(e.node(), args);
        Some(me::doit::doit_node(&rebuilt, true))
    }
    fn doit_skip_children(&self, e: &Expr) -> bool {
        me::is(e, M::Inverse) && !me::doit::inv_expand()
    }
    fn shape(&self, e: &Expr) -> Option<Result<crate::ext::ShapeAttr>> {
        if !me::is_matrix(e) {
            return None;
        }
        Some(me::shape(e).map(|(rows, cols)| Some(Some(vec![rows, cols]))))
    }
    fn zero_like(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        Some(me::derivative::zero_like(cx, e))
    }
    fn elementwise(
        &self,
        cx: &Context,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
    ) -> Option<Result<Expr>> {
        me::is_explicit(e).then(|| crate::matrix_node::map(cx, e, f))
    }
    fn is_eq(&self, lhs: &Expr, rhs: &Expr) -> Option<bool> {
        me::ops::is_eq(lhs, rhs)
    }
    fn negate(&self, _cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        Some(me::ops::neg(e))
    }
    fn expand(&self, _cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        me::class(e)
            .is_some_and(|c| c.is_matrix() && !c.is_explicit())
            .then(|| me::expand::expand(e, false))
    }
    fn as_real_imag(&self, _cx: &Context, e: &Expr) -> Option<Result<(Expr, Expr)>> {
        me::is_matrix(e).then(|| me::doit::as_real_imag(e))
    }
    fn eval_func(&self, cx: &Context, f: Func, e: &Expr) -> Option<Result<Expr>> {
        if !me::is_matrix(e) {
            return None;
        }
        Some(match f {
            Func::Conjugate => me::doit::conjugate(e),
            Func::Transpose => me::doit::transpose(e),
            Func::Adjoint => me::doit::adjoint(e),
            Func::Re | Func::Im => {
                me::doit::as_real_imag(e).map(|(re, im)| if f == Func::Re { re } else { im })
            }
            Func::Floor | Func::Ceiling => Err(crate::Error::Type(
                if me::is_explicit(e) {
                    "unsupported operand type(s) for +=: 'Zero' and 'ImmutableDenseMatrix'"
                } else {
                    "Mix of Matrix and Scalar symbols"
                }
                .into(),
            )),
            Func::Exp if me::is_explicit(e) => crate::matrix_node::to_matrix(e)
                .and_then(|m| cx.matrix_exp(&m).map_err(Into::into))
                .map(|m| crate::matrix_node::from_matrix(cx, &m)),
            _ => return None,
        })
    }
    fn modulo(&self, _cx: &Context, _a: &Expr, b: &Expr) -> Option<Result<Expr>> {
        me::class(b)
            .is_some()
            .then(|| Err(crate::Error::NotImplemented(String::new())))
    }
    fn power_node(&self, cx: &Context, base: &Expr, exp: &Expr) -> Option<Result<Expr>> {
        Some(me::matpow::new(cx, base, exp))
    }
    fn getitem_flat(&self, e: &Expr, index: &Expr) -> Option<Result<Expr>> {
        Some(me::matexpr::getitem_flat(e, index))
    }
}
