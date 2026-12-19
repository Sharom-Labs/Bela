//! Prefix construction and operator dispatch (SymPy 1.14, BSD-3-Clause).
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Node, Result};

pub enum PrefixResult {
    Fallback,
    Expression(Expr),
    Search(Expr),
}
pub fn is_prefix(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(crate::units::head::PREFIX, _))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnitsPrefixContext {
    fn unit_prefix(
        &self,
        name: &Expr,
        abbrev: &Expr,
        exponent: &Expr,
        base: &Expr,
        latex: Option<&str>,
    ) -> Result<Expr>;
    fn unit_prefix_scale(&self, p: &Expr) -> Result<Expr>;
    /// Select by mathematical scale, in registry order (decimal then binary).
    /// The host supplies current metadata lazily; no registry/classes are cached
    /// here and errors after a first match are never needlessly triggered.
    fn unit_prefix_index(
        &self,
        factor: &Expr,
        scale_at: &mut impl FnMut(usize) -> Result<Option<Expr>>,
    ) -> Result<Option<usize>>;
    /// Fallback requests the normal Expr operator; scale is obtained by the
    /// binding from other.scale_factor, allowing custom expression classes.
    fn unit_prefix_binary(
        &self,
        op: &str,
        prefix: &Expr,
        other: &Expr,
        scale: Option<&Expr>,
        quantity: bool,
        reverse_is_one: bool,
    ) -> Result<PrefixResult>;
}

impl UnitsPrefixContext for crate::Context {
    fn unit_prefix(
        &self,
        name: &Expr,
        abbrev: &Expr,
        exponent: &Expr,
        base: &Expr,
        latex: Option<&str>,
    ) -> Result<Expr> {
        self.check_all([name, abbrev, exponent, base])?;
        let factor = self.pow(base, exponent)?;
        let metadata = latex
            .map(|s| self.symbol(s))
            .unwrap_or_else(|| self.tuple_(vec![]));
        Ok(self.intern_physics(Node::Compound(
            crate::units::head::PREFIX,
            vec![
                name.clone(),
                abbrev.clone(),
                exponent.clone(),
                base.clone(),
                metadata,
                factor,
            ]
            .into(),
        )))
    }
    fn unit_prefix_scale(&self, p: &Expr) -> Result<Expr> {
        {
            let Node::Compound(_, a) = p.node() else {
                unreachable!()
            };
            Ok(a[5].clone())
        }
    }
    fn unit_prefix_index(
        &self,
        factor: &Expr,
        scale_at: &mut impl FnMut(usize) -> Result<Option<Expr>>,
    ) -> Result<Option<usize>> {
        self.check(factor)?;
        for index in 0.. {
            let Some(scale) = scale_at(index)? else {
                return Ok(None);
            };
            self.check(&scale)?;
            if scale == *factor {
                return Ok(Some(index));
            }
        }
        unreachable!()
    }
    fn unit_prefix_binary(
        &self,
        op: &str,
        prefix: &Expr,
        other: &Expr,
        scale: Option<&Expr>,
        quantity: bool,
        reverse_is_one: bool,
    ) -> Result<PrefixResult> {
        let own = self.unit_prefix_scale(prefix)?;
        match op {
            "mul" => {
                if !is_prefix(other) && !quantity {
                    return Ok(PrefixResult::Fallback);
                }
                let factor = self.mul([own.clone(), scale.unwrap().clone()])?;
                if is_prefix(other) {
                    if factor.is_one() {
                        return Ok(PrefixResult::Expression(self.one()));
                    }
                    return Ok(PrefixResult::Search(factor));
                }
                self.mul([own, other.clone()]).map(PrefixResult::Expression)
            }
            "div" => {
                let Some(scale) = scale else {
                    return Ok(PrefixResult::Fallback);
                };
                let factor = self.div(&own, scale)?;
                if factor.is_one() {
                    return Ok(PrefixResult::Expression(self.one()));
                }
                if is_prefix(other) {
                    return Ok(PrefixResult::Search(factor));
                }
                self.div(&own, other).map(PrefixResult::Expression)
            }
            "rdiv" => {
                if reverse_is_one {
                    return self.div(&self.one(), &own).map(PrefixResult::Search);
                }
                self.div(other, &own).map(PrefixResult::Expression)
            }
            _ => unreachable!(),
        }
    }
}
