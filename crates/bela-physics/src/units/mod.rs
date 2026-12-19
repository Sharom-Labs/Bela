//! Physical units. Native Dimension keeps its optional display symbol out
//! of Basic.args and mathematical equality, as SymPy does.
#[allow(unused_imports)]
use crate::prelude::*;
pub mod catalogues;
pub mod dimension_system;
pub mod exact;

pub mod head;
pub mod logarithmic;
pub mod prefix;
pub mod quantity;
pub mod si;

#[cfg(test)]
mod simplify_stage_tests;
pub mod unit_system;
pub use dimension_system::{Dependencies, DimensionRules, TypedDependencies, set_type_repr};
pub use prefix::{PrefixResult, is_prefix};
pub use quantity::is_quantity;
pub use unit_system::set_detailed_unpack_errors;

use crate::{Error, Expr, Node, Result};
use bela_core::ext::physics_heads as native_heads;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnitClass {
    Dimension,
    DimensionSystem,
    Prefix,
    Quantity = native_heads::QUANTITY_INDEX as isize,
    PhysicalConstant = native_heads::PHYSICAL_CONSTANT_INDEX as isize,
}
impl UnitClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dimension => "Dimension",
            Self::DimensionSystem => "DimensionSystem",
            Self::Prefix => "Prefix",
            Self::Quantity => "Quantity",
            Self::PhysicalConstant => "PhysicalConstant",
        }
    }
}

pub(crate) fn is_dimension(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(crate::units::head::DIMENSION, _))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnitsContext {
    fn unit_dimension_power(&self, dimension: &Expr, exponent: &Expr) -> Result<Expr>;
    fn unit_dimension_binary(
        &self,
        op: &str,
        dimension: &Expr,
        other: Option<&Expr>,
    ) -> Result<Expr>;
    fn unit_dimension(&self, name: &Expr, symbol: Option<&Expr>) -> Result<Expr>;
}

impl UnitsContext for crate::Context {
    fn unit_dimension_power(&self, dimension: &Expr, exponent: &Expr) -> Result<Expr> {
        self.unit_dimension(&self.pow(&dimension.args()[0], exponent)?, None)
    }
    fn unit_dimension_binary(
        &self,
        op: &str,
        dimension: &Expr,
        other: Option<&Expr>,
    ) -> Result<Expr> {
        let Some(other) = other else {
            return Ok(dimension.clone());
        };
        match op {
            "pow" => self.unit_dimension_power(dimension, other),
            "add" => {
                if crate::traverse::post_order(std::slice::from_ref(other))
                    .into_iter()
                    .any(|e| is_quantity(&e))
                {
                    return Err(Error::Type("cannot sum dimension and quantity".into()));
                }
                if dimension == other {
                    Ok(dimension.clone())
                } else {
                    self.add([dimension.clone(), other.clone()])
                }
            }
            "mul" => {
                if crate::traverse::post_order(std::slice::from_ref(other))
                    .into_iter()
                    .any(|e| is_quantity(&e))
                {
                    return Err(Error::Type("cannot sum dimension and quantity".into()));
                }
                if is_dimension(other) {
                    return self.unit_dimension(
                        &self.mul([dimension.args()[0].clone(), other.args()[0].clone()])?,
                        None,
                    );
                }
                if self.free_symbols(other).is_empty() {
                    return Ok(dimension.clone());
                }
                self.mul([dimension.clone(), other.clone()])
            }
            "div" => {
                self.unit_dimension_binary("mul", dimension, Some(&self.pow(other, &self.int(-1))?))
            }
            "rdiv" => self.unit_dimension_binary(
                "mul",
                &self.unit_dimension_power(dimension, &self.int(-1))?,
                Some(other),
            ),
            _ => Err(Error::InvalidArgument("unknown dimension operation".into())),
        }
    }
    fn unit_dimension(&self, name: &Expr, symbol: Option<&Expr>) -> Result<Expr> {
        self.check(name)?;
        if matches!(name.node(), Node::Str(_)) || !crate::build::matching::is_expr(name) {
            return Err(Error::Type(
                "Dimension name needs to be a valid math expression".into(),
            ));
        }
        if let Some(symbol) = symbol {
            self.check(symbol)?;
        }
        Ok(self.intern_physics(Node::Compound(
            crate::units::head::DIMENSION,
            vec![
                name.clone(),
                symbol.cloned().unwrap_or_else(|| self.tuple_(vec![])),
            ]
            .into(),
        )))
    }
}
