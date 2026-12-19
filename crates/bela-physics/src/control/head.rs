//! The `Compound` heads of the control systems classes (`crate::ext`): each
//! [`ControlClass`] as an extension head of family `CONTROL`, its index the
//! class's discriminant.
#[allow(unused_imports)]
use crate::prelude::*;

use super::ControlClass;
use crate::ext::{ExtHead, families::CONTROL, flags::*};
use crate::{Compound, Expr, Node};
pub use bela_core::ext::physics_heads::{
    PID_CONTROLLER, STATE_SPACE, TRANSFER_FUNCTION, TRANSFER_FUNCTION_MATRIX,
};

const fn h(c: ControlClass, flags: u32) -> Compound {
    Compound::Ext(ExtHead::new(CONTROL, c as u16, flags))
}

pub const SISO: Compound = h(ControlClass::Siso, DOIT | NOT_EXPR);
pub const MIMO: Compound = h(ControlClass::Mimo, DOIT | NOT_EXPR);
pub const MIMO_SERIES: Compound = h(ControlClass::MIMOSeries, DOIT | NOT_EXPR);
pub const MIMO_PARALLEL: Compound = h(ControlClass::MIMOParallel, DOIT | NOT_EXPR);
pub const MIMO_FEEDBACK: Compound = h(ControlClass::MIMOFeedback, DOIT | NOT_EXPR);
pub const SERIES: Compound = h(ControlClass::Series, DOIT | NOT_EXPR);
pub const PARALLEL: Compound = h(ControlClass::Parallel, DOIT | NOT_EXPR);
pub const FEEDBACK: Compound = h(ControlClass::Feedback, DOIT | NOT_EXPR);

impl ControlClass {
    /// Every class, by discriminant.
    pub const ALL_CLASSES: [ControlClass; 12] = [
        ControlClass::Siso,
        ControlClass::Mimo,
        ControlClass::TransferFunction,
        ControlClass::TransferFunctionMatrix,
        ControlClass::MIMOSeries,
        ControlClass::MIMOParallel,
        ControlClass::MIMOFeedback,
        ControlClass::PIDController,
        ControlClass::Series,
        ControlClass::Parallel,
        ControlClass::Feedback,
        ControlClass::StateSpace,
    ];

    /// The class's `Compound` head.
    pub const fn head(self) -> Compound {
        match self {
            ControlClass::Siso => SISO,
            ControlClass::Mimo => MIMO,
            ControlClass::TransferFunction => TRANSFER_FUNCTION,
            ControlClass::TransferFunctionMatrix => TRANSFER_FUNCTION_MATRIX,
            ControlClass::MIMOSeries => MIMO_SERIES,
            ControlClass::MIMOParallel => MIMO_PARALLEL,
            ControlClass::MIMOFeedback => MIMO_FEEDBACK,
            ControlClass::PIDController => PID_CONTROLLER,
            ControlClass::Series => SERIES,
            ControlClass::Parallel => PARALLEL,
            ControlClass::Feedback => FEEDBACK,
            ControlClass::StateSpace => STATE_SPACE,
        }
    }

    /// The class of a head of this family.
    pub fn of(k: Compound) -> Option<ControlClass> {
        match k {
            Compound::Ext(h) if h.family == CONTROL => {
                Self::ALL_CLASSES.get(usize::from(h.index)).copied()
            }
            _ => None,
        }
    }

    /// The class of `e`'s head, if it is of this family.
    pub fn of_expr(e: &Expr) -> Option<ControlClass> {
        match e.node() {
            Node::Compound(k, _) => Self::of(*k),
            _ => None,
        }
    }
}
