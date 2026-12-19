//! Registration of the physics families with the kernel (`crate::ext`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::Fact;
use crate::ext::{ExtFamily, ExtHead, families, register};
use crate::{Context, Expr, Result};

use super::control::ControlClass;
use super::secondquant::SqClass;
use super::units::{UnitClass, is_quantity};

struct Units;
struct Control;
struct SecondQuant;

impl ExtFamily for Units {
    fn name(&self, head: ExtHead) -> &'static str {
        UnitClass::ALL_CLASSES[usize::from(head.index)].name()
    }

    /// `Dimension.__pow__`.
    fn power(&self, cx: &Context, base: &Expr, exp: &Expr) -> Option<Result<Expr>> {
        Some(cx.unit_dimension_power(base, exp))
    }

    fn rebuild(&self, cx: &Context, head: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        match UnitClass::ALL_CLASSES[usize::from(head.index)] {
            UnitClass::Prefix => cx.unit_prefix(&args[0], &args[1], &args[2], &args[3], None),
            c @ (UnitClass::Quantity | UnitClass::PhysicalConstant) => cx.unit_quantity(
                c == UnitClass::PhysicalConstant,
                &args[0],
                &args[1],
                [None; 4],
                false,
            ),
            UnitClass::DimensionSystem => cx.unit_dimension_system_rebuild(&args),
            UnitClass::Dimension => cx.unit_dimension(&args[0], None),
        }
    }

    /// `Quantity._eval_subs`: another quantity for a different quantity
    /// leaves this one.
    fn subs(
        &self,
        _cx: &Context,
        e: &Expr,
        old: &Expr,
        new: &Expr,
    ) -> Option<Result<Option<Expr>>> {
        (is_quantity(new) && e != old).then(|| Ok(Some(e.clone())))
    }

    fn facts(&self, head: ExtHead) -> Option<&'static [(Fact, bool)]> {
        Some(match UnitClass::ALL_CLASSES[usize::from(head.index)] {
            UnitClass::Dimension | UnitClass::Quantity | UnitClass::PhysicalConstant => &[
                (Fact::Positive, true),
                (Fact::Real, true),
                (Fact::Commutative, true),
            ],
            UnitClass::DimensionSystem => &[],
            UnitClass::Prefix => &[(Fact::Commutative, true)],
        })
    }

    /// `Quantity._eval_derivative`.
    fn derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Option<Result<Expr>> {
        Some(Ok(if e == s { cx.one() } else { cx.zero() }))
    }
}

impl ExtFamily for Control {
    fn name(&self, head: ExtHead) -> &'static str {
        ControlClass::ALL_CLASSES[usize::from(head.index)].name()
    }

    /// The control classes have no class facts.
    fn facts(&self, _head: ExtHead) -> Option<&'static [(Fact, bool)]> {
        Some(&[])
    }

    fn rebuild(&self, cx: &Context, head: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        cx.control_new(ControlClass::ALL_CLASSES[usize::from(head.index)], args)
    }

    /// `TransferFunction._eval_subs` (and `PIDController`'s, inherited).
    fn subs(&self, cx: &Context, e: &Expr, old: &Expr, new: &Expr) -> Option<Result<Option<Expr>>> {
        Some(cx.control_eval_subs(e, old, new))
    }

    fn evalf(&self, cx: &Context, e: &Expr, prec: i64) -> Option<Option<Expr>> {
        Some(cx.control_eval_evalf(e, prec))
    }

    fn simplify(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        Some(cx.control_eval_simplify(e))
    }

    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        Some(if head_of(e) == Some(ControlClass::PIDController) {
            cx.control_doit(e)
        } else {
            cx.rebuild(e.node(), args).and_then(|r| cx.control_doit(&r))
        })
    }
}

fn head_of(e: &Expr) -> Option<ControlClass> {
    ControlClass::of_expr(e)
}

impl ExtFamily for SecondQuant {
    fn name(&self, head: ExtHead) -> &'static str {
        SqClass::ALL_CLASSES[usize::from(head.index)].name()
    }

    /// `is_commutative` is a class attribute (`Dagger` has none).
    fn facts(&self, head: ExtHead) -> Option<&'static [(Fact, bool)]> {
        Some(
            match SqClass::ALL_CLASSES[usize::from(head.index)].commutative() {
                Some(true) => &[(Fact::Commutative, true)],
                Some(false) => &[(Fact::Commutative, false)],
                None => &[],
            },
        )
    }

    fn rebuild(&self, cx: &Context, head: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        cx.sq_new(SqClass::ALL_CLASSES[usize::from(head.index)], args)
    }

    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        Some(cx.sq_doit_node(e, args))
    }
}

struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::clear_wave_memo();
    }

    fn state_at_default(&self) -> bool {
        super::quantum::represent::at_default() && super::secondquant::at_default()
    }
}

/// Register the physics families (idempotent and cheap: the bindings call it
/// at start-up, and the constructors of physics nodes before building one).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        register(families::UNITS, &Units);
        register(families::CONTROL, &Control);
        register(families::SECOND_QUANT, &SecondQuant);
        crate::ext::lifecycle::register(&Lifecycle);
        super::print::install();
    });
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FamiliesContextInternal {
    /// Intern a node of a physics family, registering the families first so
    /// that the kernel finds their behaviour for every existing node.
    fn intern_physics(&self, node: crate::Node) -> crate::Expr;
}

impl FamiliesContextInternal for crate::Context {
    fn intern_physics(&self, node: crate::Node) -> crate::Expr {
        install();
        self.intern(node)
    }
}

#[cfg(test)]
mod tests {
    //! The head flags replace class checks the kernel made by family or by
    //! class; these pin them to those checks.
    use super::super::control::ControlClass;
    use super::super::secondquant::SqClass;
    use super::super::units::UnitClass;
    use crate::Compound;
    use crate::ext::flags::*;

    fn has(k: Compound, flag: u32) -> bool {
        matches!(k, Compound::Ext(h) if h.has(flag))
    }

    #[test]
    fn control_heads() {
        for c in ControlClass::ALL_CLASSES {
            let k = c.head();
            assert!(has(k, NOT_EXPR) && has(k, DOIT), "{c:?}");
            let tf = matches!(
                c,
                ControlClass::TransferFunction | ControlClass::PIDController
            );
            assert_eq!(has(k, SUBS), tf, "{c:?}");
            assert_eq!(
                has(k, SIMPLIFY),
                tf || c == ControlClass::TransferFunctionMatrix,
                "{c:?}"
            );
            assert_eq!(
                has(k, EVALF),
                tf || matches!(
                    c,
                    ControlClass::TransferFunctionMatrix | ControlClass::StateSpace
                ),
                "{c:?}"
            );
        }
    }

    #[test]
    fn second_quantization_heads() {
        for c in SqClass::ALL_CLASSES {
            let k = c.head();
            assert!(has(k, FIXED_COMMUTATIVITY) && has(k, DOIT), "{c:?}");
            assert_eq!(has(k, MAYBE_NC), c.commutative() != Some(true), "{c:?}");
        }
    }

    #[test]
    fn unit_heads() {
        for c in UnitClass::ALL_CLASSES {
            let k = c.head();
            let quantity = matches!(c, UnitClass::Quantity | UnitClass::PhysicalConstant);
            for flag in [
                SUBS,
                DERIVATIVE,
                NO_FREE_SYMBOLS,
                SIMPLIFY_STAGE,
                ATOM,
                MUL_PRINT_LAST,
            ] {
                assert_eq!(has(k, flag), quantity, "{c:?} {flag:#x}");
            }
            assert_eq!(has(k, EXPR), c != UnitClass::DimensionSystem, "{c:?}");
            assert_eq!(
                has(k, NOT_A_NUMBER),
                matches!(c, UnitClass::Dimension | UnitClass::DimensionSystem),
                "{c:?}"
            );
            assert_eq!(has(k, POWER), c == UnitClass::Dimension, "{c:?}");
            assert_eq!(has(k, MUL_PRINT_PREFIX), c == UnitClass::Prefix, "{c:?}");
            assert!(
                matches!(k, Compound::Ext(h) if h.public_args().is_some()),
                "{c:?}"
            );
        }
    }
}
