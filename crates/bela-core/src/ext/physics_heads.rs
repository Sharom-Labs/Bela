//! Built-in physics head identities needed by lower-level expression readers.
//! The physics crate retains the implementations of these classes.

use super::{ExtHead, families, flags::*};
use crate::{Compound, Expr, Node};

pub const TRANSFER_FUNCTION_INDEX: u16 = 2;
pub const TRANSFER_FUNCTION_MATRIX_INDEX: u16 = 3;
pub const PID_CONTROLLER_INDEX: u16 = 7;
pub const STATE_SPACE_INDEX: u16 = 11;

const fn control(index: u16, flags: u32) -> Compound {
    Compound::Ext(ExtHead::new(families::CONTROL, index, flags))
}

pub const TRANSFER_FUNCTION: Compound = control(
    TRANSFER_FUNCTION_INDEX,
    SUBS | EVALF | SIMPLIFY | DOIT | NOT_EXPR,
);
pub const TRANSFER_FUNCTION_MATRIX: Compound = control(
    TRANSFER_FUNCTION_MATRIX_INDEX,
    public(1) | EVALF | SIMPLIFY | DOIT | NOT_EXPR,
);
pub const PID_CONTROLLER: Compound = control(
    PID_CONTROLLER_INDEX,
    public(3) | SUBS | EVALF | SIMPLIFY | DOIT | NOT_EXPR,
);
pub const STATE_SPACE: Compound = control(STATE_SPACE_INDEX, public(4) | EVALF | DOIT | NOT_EXPR);

pub const QUANTITY_INDEX: u16 = 3;
pub const PHYSICAL_CONSTANT_INDEX: u16 = 4;
const QUANTITY_FLAGS: u32 =
    public(2) | SUBS | DERIVATIVE | NO_FREE_SYMBOLS | SIMPLIFY_STAGE | ATOM | EXPR | MUL_PRINT_LAST;
pub const QUANTITY: Compound = Compound::Ext(ExtHead::new(
    families::UNITS,
    QUANTITY_INDEX,
    QUANTITY_FLAGS,
));
pub const PHYSICAL_CONSTANT: Compound = Compound::Ext(ExtHead::new(
    families::UNITS,
    PHYSICAL_CONSTANT_INDEX,
    QUANTITY_FLAGS,
));

/// Whether the expression is a physical quantity or a physical constant.
pub fn is_quantity(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(QUANTITY | PHYSICAL_CONSTANT, _))
}
