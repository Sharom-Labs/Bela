//! UnitSystem dimensional expression and factor collection (SymPy 1.14).
use super::{is_dimension, is_quantity};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Error, Expr, Node, Result};

use std::sync::atomic::{AtomicBool, Ordering};
static DETAILED_UNPACK: AtomicBool = AtomicBool::new(false);
pub fn set_detailed_unpack_errors(value: bool) {
    DETAILED_UNPACK.store(value, Ordering::Relaxed);
}

fn pair(mut values: Vec<Expr>) -> Result<(Expr, Expr)> {
    if values.len() != 2 {
        return Err(Error::InvalidArgument(if values.len() > 2 {
            if DETAILED_UNPACK.load(Ordering::Relaxed) {
                format!(
                    "too many values to unpack (expected 2, got {})",
                    values.len()
                )
            } else {
                "too many values to unpack (expected 2)".into()
            }
        } else {
            format!(
                "not enough values to unpack (expected 2, got {})",
                values.len()
            )
        }));
    }
    let dim = values.pop().unwrap();
    Ok((values.pop().unwrap(), dim))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnitsUnitSystemContext {
    fn unit_system_dimensional_expr(
        &self,
        e: &Expr,
        quantity_dimension: &mut impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Expr>;
    fn unit_system_collect_factor_dimension(
        &self,
        system: Option<&Expr>,
        e: &Expr,
        quantity_data: &mut impl FnMut(&Expr) -> Result<(Expr, Expr)>,
    ) -> Result<Vec<Expr>>;
    /// Host classification is schema transport only. Dimension normalization,
    /// equivalence, validation and the single result pair belong to the engine.
    fn unit_system_collect_factor_dimension_with_application(
        &self,
        system: Option<&Expr>,
        e: &Expr,
        quantity_data: &mut impl FnMut(&Expr) -> Result<(Expr, Expr)>,
        application: &mut impl FnMut(&Expr) -> Result<bool>,
    ) -> Result<Vec<Expr>>;
    /// Validate a quantity's own scale against its own declared dimension.
    /// Missing declarations are intentionally skipped, not zipped to another
    /// key. The host callback supplies dimensional expressions, not policy.
    fn unit_validate_scale_factors(
        &self,
        system: &Expr,
        factors: &[(Expr, Expr)],
        dimensions: &[(Expr, Option<Expr>)],
        dimensional_expr: &mut impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Expr>;
}

impl UnitsUnitSystemContext for crate::Context {
    fn unit_system_dimensional_expr(
        &self,
        e: &Expr,
        quantity_dimension: &mut impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        if is_quantity(e) {
            return quantity_dimension(e);
        }
        match e.node() {
            Node::Mul(_) => self.mul(
                crate::order::sympy_args(e)
                    .iter()
                    .map(|v| self.unit_system_dimensional_expr(v, quantity_dimension))
                    .collect::<Result<Vec<_>>>()?,
            ),
            Node::Pow([base, exponent]) => self.pow(
                &self.unit_system_dimensional_expr(base, quantity_dimension)?,
                exponent,
            ),
            Node::Add(_) => self
                .unit_system_dimensional_expr(&crate::order::sympy_args(e)[0], quantity_dimension),
            Node::Compound(Compound::Derivative, a) => {
                let mut dim = self.unit_system_dimensional_expr(&a[0], quantity_dimension)?;
                for vc in &a[1..] {
                    dim = self.div(
                        &dim,
                        &self.pow(
                            &self
                                .unit_system_dimensional_expr(&vc.args()[0], quantity_dimension)?,
                            &vc.args()[1],
                        )?,
                    )?;
                }
                Ok(dim)
            }
            Node::Func(..) | Node::Apply(..) => {
                let args = e
                    .args()
                    .iter()
                    .map(|a| self.unit_system_dimensional_expr(a, quantity_dimension))
                    .collect::<Result<Vec<_>>>()?;
                if args.iter().all(|a| *a == self.one()) {
                    Ok(self.one())
                } else {
                    self.rebuild(e.node(), args)
                }
            }
            _ => Ok(self.one()),
        }
    }
    fn unit_system_collect_factor_dimension(
        &self,
        system: Option<&Expr>,
        e: &Expr,
        quantity_data: &mut impl FnMut(&Expr) -> Result<(Expr, Expr)>,
    ) -> Result<Vec<Expr>> {
        self.unit_system_collect_factor_dimension_with_application(
            system,
            e,
            quantity_data,
            &mut |_| Ok(false),
        )
    }
    fn unit_system_collect_factor_dimension_with_application(
        &self,
        system: Option<&Expr>,
        e: &Expr,
        quantity_data: &mut impl FnMut(&Expr) -> Result<(Expr, Expr)>,
        application: &mut impl FnMut(&Expr) -> Result<bool>,
    ) -> Result<Vec<Expr>> {
        if is_quantity(e) {
            let (f, d) = quantity_data(e)?;
            return Ok(vec![f, d]);
        }
        let one_dim = self.unit_dimension(&self.one(), None)?;
        let applied = matches!(e.node(), Node::Func(..) | Node::Apply(..))
            || (matches!(e.node(), Node::Opaque(..)) && application(e)?);
        let mut pair_for = |this: &Self, e: &Expr, q: &mut _| {
            pair(this.unit_system_collect_factor_dimension_with_application(
                system,
                e,
                q,
                application,
            )?)
        };
        let (factor, dim) = match e.node() {
            Node::Mul(_) => {
                let args = crate::order::sympy_args(e);
                let mut factor = self.one();
                let mut dim = one_dim;
                for arg in args.iter() {
                    let (f, d) = pair_for(self, arg, quantity_data)?;
                    factor = self.mul([factor, f])?;
                    dim = self.unit_dimension_binary("mul", &dim, Some(&d))?;
                }
                (factor, dim)
            }
            Node::Pow([base, exp]) => {
                let (factor, dim) = pair_for(self, base, quantity_data)?;
                let (ef, ed) = pair_for(self, exp, quantity_data)?;
                let dimless = self
                    .unit_dimensional_dependencies(
                        system.ok_or_else(|| {
                            Error::Attribute(
                                "'NoneType' object has no attribute 'is_dimensionless'".into(),
                            )
                        })?,
                        &ed,
                        false,
                    )?
                    .is_empty();
                let exponent = if dimless {
                    ef.clone()
                } else {
                    self.unit_dimension_binary("mul", &ed, Some(&ef))?
                };
                (self.pow(&factor, &ef)?, self.pow(&dim, &exponent)?)
            }
            Node::Add(_) => {
                let args = crate::order::sympy_args(e);
                let (mut factor, dim) = pair_for(self, &args[0], quantity_data)?;
                let deps = self.unit_dimensional_dependencies(
                    system.ok_or_else(|| {
                        Error::Attribute(
                            "'NoneType' object has no attribute 'equivalent_dims'".into(),
                        )
                    })?,
                    &dim,
                    false,
                )?;
                for arg in &args[1..] {
                    let (f, d) = pair_for(self, arg, quantity_data)?;
                    let other = self.unit_dimensional_dependencies(
                        system.ok_or_else(|| {
                            Error::Attribute(
                                "'NoneType' object has no attribute 'equivalent_dims'".into(),
                            )
                        })?,
                        &d,
                        false,
                    )?;
                    if deps.len() != other.len()
                        || !deps
                            .iter()
                            .all(|(k, v)| other.iter().any(|(a, b)| a == k && b == v))
                    {
                        return Err(Error::InvalidArgument(format!(
                            "Dimension of \"{arg}\" is {d}, but it should be {dim}"
                        )));
                    }
                    factor = self.add([factor, f])?;
                }
                (factor, dim)
            }
            Node::Compound(Compound::Derivative, args) => {
                let (mut factor, mut dim) = pair_for(self, &args[0], quantity_data)?;
                for vc in &args[1..] {
                    let (f, d) = pair_for(self, &vc.args()[0], quantity_data)?;
                    factor = self.div(&factor, &self.pow(&f, &vc.args()[1])?)?;
                    dim = self.unit_dimension_binary(
                        "div",
                        &dim,
                        Some(&self.pow(&d, &vc.args()[1])?),
                    )?;
                }
                (factor, dim)
            }
            _ if applied => {
                let mut factors = vec![];
                let mut dims = vec![];
                for arg in e.args() {
                    let (f, d) = pair_for(self, arg, quantity_data)?;
                    factors.push(f);
                    dims.push(
                        if self
                            .unit_dimensional_dependencies(
                                system.ok_or_else(|| {
                                    Error::Attribute(
                                        "'NoneType' object has no attribute 'is_dimensionless'"
                                            .into(),
                                    )
                                })?,
                                &d,
                                false,
                            )?
                            .is_empty()
                        {
                            one_dim.clone()
                        } else {
                            d
                        },
                    );
                }
                let dim = dims.first().cloned().unwrap_or(one_dim);
                for other in dims.iter().skip(1) {
                    if !self.unit_dimensions_equivalent(
                        system.ok_or_else(|| {
                            Error::Attribute(
                                "'NoneType' object has no attribute 'equivalent_dims'".into(),
                            )
                        })?,
                        &dim,
                        other,
                    )? {
                        return Err(Error::InvalidArgument(format!(
                            "Dimension of \"{e}\" is {other}, but it should be {dim}"
                        )));
                    }
                }
                (self.rebuild(e.node(), factors)?, dim)
            }
            _ if is_dimension(e) => (self.one(), e.clone()),
            _ => (e.clone(), one_dim),
        };
        Ok(vec![factor, dim])
    }
    fn unit_validate_scale_factors(
        &self,
        system: &Expr,
        factors: &[(Expr, Expr)],
        dimensions: &[(Expr, Option<Expr>)],
        dimensional_expr: &mut impl FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        let mut dimex = self.one();
        for (quantity, factor) in factors {
            let Some((_, Some(dimension))) = dimensions.iter().find(|(key, _)| key == quantity)
            else {
                continue;
            };
            dimex = dimensional_expr(factor)?;
            if !dimex.is_one() && !self.unit_dimensions_equivalent(system, dimension, &dimex)? {
                return Err(Error::InvalidArgument(
                    "quantity value and dimension mismatch".into(),
                ));
            }
        }
        Ok(dimex)
    }
}
