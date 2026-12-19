//! Atomic quantities and display metadata (SymPy 1.14, BSD-3-Clause).
use super::UnitClass;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Node, Result};
pub use bela_core::ext::physics_heads::is_quantity;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnitsQuantityContext {
    fn unit_quantity(
        &self,
        physical: bool,
        name: &Expr,
        abbrev: &Expr,
        display: [Option<&str>; 4],
        prefixed: bool,
    ) -> Result<Expr>;
    /// Composite quantity scales (master #27821). Direct operands are
    /// resolved by the metadata owner, preserving its dynamic overrides.
    /// Atoms return None so the owner can use its ordinary registry lookup.
    fn unit_composite_scale_factor(
        &self,
        expression: &Expr,
        lookup: &mut impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Option<Expr>>;
    fn unit_replace_quantities(&self, e: &Expr, map: &crate::hash::ExprMap<Expr>) -> Result<Expr>;
    fn unit_replace_prefixes(&self, e: &Expr) -> Result<Expr>;
}

impl UnitsQuantityContext for crate::Context {
    fn unit_quantity(
        &self,
        physical: bool,
        name: &Expr,
        abbrev: &Expr,
        display: [Option<&str>; 4],
        prefixed: bool,
    ) -> Result<Expr> {
        self.check_all([name, abbrev])?;
        let mut args = vec![name.clone(), abbrev.clone()];
        args.extend(display.into_iter().map(|s| {
            s.map(|s| self.symbol(s))
                .unwrap_or_else(|| self.tuple_(vec![]))
        }));
        args.push(self.boolean(prefixed));
        Ok(self.intern_physics(Node::Compound(
            if physical {
                UnitClass::PhysicalConstant
            } else {
                UnitClass::Quantity
            }
            .head(),
            args.into(),
        )))
    }
    fn unit_composite_scale_factor(
        &self,
        expression: &Expr,
        lookup: &mut impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Option<Expr>> {
        Ok(match expression.node() {
            Node::Mul(_) => {
                let factors = crate::order::sympy_args(expression)
                    .iter()
                    .map(lookup)
                    .collect::<Result<Vec<_>>>()?;
                Some(self.mul(factors)?)
            }
            Node::Pow([base, exponent]) => Some(self.pow(&lookup(base)?, exponent)?),
            _ => None,
        })
    }
    fn unit_replace_quantities(&self, e: &Expr, map: &crate::hash::ExprMap<Expr>) -> Result<Expr> {
        if let Some(value) = map.get(e) {
            return Ok(value.clone());
        }
        let mut changed = false;
        let mut args = vec![];
        for a in crate::order::sympy_args(e) {
            let b = self.unit_replace_quantities(&a, map)?;
            changed |= b != a;
            args.push(b);
        }
        if changed {
            self.rebuild(e.node(), args)
        } else {
            Ok(e.clone())
        }
    }
    fn unit_replace_prefixes(&self, e: &Expr) -> Result<Expr> {
        let mut changed = false;
        let mut args = vec![];
        for a in crate::order::sympy_args(e).iter() {
            let b = self.unit_replace_prefixes(a)?;
            changed |= b != *a;
            args.push(b);
        }
        let e = if changed {
            self.rebuild(e.node(), args)?
        } else {
            e.clone()
        };
        if super::is_prefix(&e) {
            self.unit_prefix_scale(&e)
        } else {
            Ok(e)
        }
    }
}
