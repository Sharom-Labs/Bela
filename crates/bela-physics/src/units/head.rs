//! The `Compound` heads of the physical units classes (`crate::ext`): each
//! [`UnitClass`] as an extension head of family `UNITS`, its index the
//! class's discriminant.
#[allow(unused_imports)]
use crate::prelude::*;

use super::UnitClass;
use crate::ext::{ExtHead, families::UNITS, flags::*};
use crate::{Compound, Expr, Node};
pub use bela_core::ext::physics_heads::{PHYSICAL_CONSTANT, QUANTITY};

const fn h(c: UnitClass, flags: u32) -> Compound {
    Compound::Ext(ExtHead::new(UNITS, c as u16, flags))
}

pub const DIMENSION: Compound = h(
    UnitClass::Dimension,
    public(1) | NOT_A_NUMBER | POWER | EXPR,
);
pub const DIMENSION_SYSTEM: Compound = h(UnitClass::DimensionSystem, public(3) | NOT_A_NUMBER);
pub const PREFIX: Compound = h(UnitClass::Prefix, public(4) | EXPR | MUL_PRINT_PREFIX);

impl UnitClass {
    /// Every class, by discriminant.
    pub const ALL_CLASSES: [UnitClass; 5] = [
        UnitClass::Dimension,
        UnitClass::DimensionSystem,
        UnitClass::Prefix,
        UnitClass::Quantity,
        UnitClass::PhysicalConstant,
    ];

    /// The class's `Compound` head.
    pub const fn head(self) -> Compound {
        match self {
            UnitClass::Dimension => DIMENSION,
            UnitClass::DimensionSystem => DIMENSION_SYSTEM,
            UnitClass::Prefix => PREFIX,
            UnitClass::Quantity => QUANTITY,
            UnitClass::PhysicalConstant => PHYSICAL_CONSTANT,
        }
    }

    /// The class of a head of this family.
    pub fn of(k: Compound) -> Option<UnitClass> {
        match k {
            Compound::Ext(h) if h.family == UNITS => {
                Self::ALL_CLASSES.get(usize::from(h.index)).copied()
            }
            _ => None,
        }
    }

    /// The class of `e`'s head, if it is of this family.
    pub fn of_expr(e: &Expr) -> Option<UnitClass> {
        match e.node() {
            Node::Compound(k, _) => Self::of(*k),
            _ => None,
        }
    }
}
