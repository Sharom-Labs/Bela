//! Family `ARR_EXPR`: `sympy.tensor.array.expressions`.
use crate::assume::Fact;
use crate::ext::{ExtFamily, ExtHead, families::ARR_EXPR, flags::*};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Expr, Result};

use super::super::array_expr::{self as ae, ArrClass, ArrClass as A};

/// The static flags of a class's head (see `crate::ext::flags`).
const fn flags(c: ArrClass) -> u32 {
    // Every class has its own `doit`; none has a known commutativity (an
    // `ArrayElement` commutes by its facts).
    let common = DOIT | FIXED_COMMUTATIVITY | MAYBE_NC;
    match c {
        A::ArraySymbol | A::ZeroArray | A::OneArray | A::TensorProduct => common,
        A::ArrayElement => common | DERIVATIVE | DIFF_VARIABLE,
        A::ArraySum => common | SUM,
        // The `_CodegenArrayAbstract` operations are `Basic`s.
        A::ArrayTensorProduct
        | A::ArrayAdd
        | A::PermuteDims
        | A::ArrayDiagonal
        | A::ArrayContraction
        | A::ArrayElementwiseApplyFunc
        | A::Reshape => common | BASIC,
    }
}

impl ArrClass {
    /// The class's `Compound` head.
    pub const fn head(self) -> Compound {
        Compound::Ext(ExtHead::new(ARR_EXPR, self as u16, flags(self)))
    }

    /// The class of a head of this family.
    #[inline]
    pub fn of(k: Compound) -> Option<ArrClass> {
        match k {
            Compound::Ext(h) if h.family == ARR_EXPR => {
                ArrClass::ALL.get(usize::from(h.index)).copied()
            }
            _ => None,
        }
    }
}

fn class(h: ExtHead) -> ArrClass {
    ArrClass::ALL[usize::from(h.index)]
}

pub(crate) struct ArrExprFamily;

impl ExtFamily for ArrExprFamily {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }

    fn module(&self, h: ExtHead) -> Option<&'static str> {
        Some(class(h).module())
    }

    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        ae::rebuild(cx, class(h), args)
    }

    /// An array expression's own `doit`, its arguments done.
    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        Some(ae::doit_node(&cx.rebuild_raw(e.node(), args)))
    }

    /// `ArraySum.doit(deep=deep)`.
    fn limits_doit(&self, _cx: &Context, e: &Expr, deep: bool) -> Option<Result<Expr>> {
        Some(ae::sum::doit(e, deep))
    }

    /// An `ArrayElement` commutes; an `ArraySum`'s additive identity is a
    /// shaped `ZeroArray`, never the scalar zero (commutativity still follows
    /// `Sum`); the others have no facts (`Expr` subclasses without
    /// commutativity, or `Basic`s).
    fn facts(&self, h: ExtHead) -> Option<&'static [(Fact, bool)]> {
        Some(match class(h) {
            A::ArrayElement => &[(Fact::Commutative, true)],
            A::ArraySum => &[(Fact::Zero, false)],
            _ => &[],
        })
    }

    /// `ArrayElement._eval_derivative`.
    fn derivative(&self, _cx: &Context, e: &Expr, s: &Expr) -> Option<Result<Expr>> {
        Some(ae::elements::element_derivative(e, s))
    }

    /// `.shape` (see [`bela_matrices::expressions::shape_attr`]).
    fn shape(&self, e: &Expr) -> Option<Result<crate::ext::ShapeAttr>> {
        ae::shape::class_shape_attr(e)
    }

    fn mro(&self, h: ExtHead) -> Option<Vec<&'static str>> {
        let c = class(h);
        let name = c.name();
        Some(match c {
            A::ArraySymbol | A::ZeroArray | A::OneArray => {
                vec![name, "_ArrayExpr", "Expr", "Basic"]
            }
            A::ArrayElement => vec![name, "Expr", "Basic"],
            A::ArraySum => vec![
                name,
                "Sum",
                "AddWithLimits",
                "ExprWithLimits",
                "_ArrayExpr",
                "Expr",
                "Basic",
            ],
            _ => vec![name, "_CodegenArrayAbstract", "Basic"],
        })
    }
}
