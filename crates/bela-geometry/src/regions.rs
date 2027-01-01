//! `parametric_region_list` of the geometric entities
//! (`sympy/vector/parametricregion.py`): points, curves, ellipses,
//! segments and polygons as `ParametricRegion`s.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_vector::prelude::RegionsContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;

use super::value_error;
use super::{GArg, GeomClass, class};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RegionsContext {
    /// `parametric_region_list(reg, parameter)` for an entity: `None` when
    /// `reg` is not one SymPy registers.
    fn geometry_region_list(&self, reg: &Expr, parameter: &GArg) -> Result<Option<Vec<Expr>>>;
}

impl RegionsContext for crate::Context {
    fn geometry_region_list(&self, reg: &Expr, parameter: &GArg) -> Result<Option<Vec<Expr>>> {
        let Some(g) = class(reg) else {
            return Ok(None);
        };
        let fail =
            || value_error("SymPy cannot determine parametric representation of the region.");
        Ok(Some(match g {
            g if g.is_point() => vec![self.parametric_region(reg.args().to_vec(), &[])?],
            GeomClass::Curve => {
                let t = reg.args()[1].args()[0].clone();
                let p = self.curve_arbitrary_point(reg, &GArg::Expr(t))?;
                vec![self.parametric_region(p.args().to_vec(), &[reg.args()[1].clone()])?]
            }
            GeomClass::Ellipse | GeomClass::Circle => {
                let p = self.ellipse_arbitrary_point(reg, parameter)?;
                let t = self.real_symbol(parameter, "t")?;
                let two_pi = self.mul([self.integer(2), self.gpi()])?;
                let bounds = self.tuple(&[t, self.zero(), two_pi])?;
                vec![self.parametric_region(p.args().to_vec(), &[bounds])?]
            }
            g if g.is_segment() => vec![self.segment_region(reg, parameter)?],
            g if g.is_polygon() => self
                .polygon_sides(reg)?
                .iter()
                .map(|s| self.segment_region(s, parameter))
                .collect::<Result<_>>()?,
            _ => return Err(fail()),
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RegionsContextInternal {
    /// The region of a segment: bounds from the first coordinate that
    /// solves for the parameter at both ends.
    fn segment_region(&self, s: &Expr, parameter: &GArg) -> Result<Expr>;
}

impl RegionsContextInternal for crate::Context {
    fn segment_region(&self, s: &Expr, parameter: &GArg) -> Result<Expr> {
        let t = self.real_symbol(parameter, "t")?;
        let def = self.linear_point_at(s, &t)?;
        let (p1, p2) = (&s.args()[0], &s.args()[1]);
        let mut bounds = None;
        let mut unsolved = None;
        for i in 0..3 {
            let (Some(d), Some(a), Some(b)) =
                (def.args().get(i), p1.args().get(i), p2.args().get(i))
            else {
                return Err(crate::Error::Index("tuple index out of range".into()));
            };
            let ends = [a, b].map(|end| self.vsolve_default(&self.sub(d, end)?, &t));
            let [lower, upper] = match ends {
                [Ok(lower), Ok(upper)] => [lower, upper],
                // Another coordinate can tell.
                [Err(error @ crate::Error::NotImplemented(_)), _]
                | [_, Err(error @ crate::Error::NotImplemented(_))] => {
                    unsolved = Some(error);
                    continue;
                }
                [Err(error), _] | [_, Err(error)] => return Err(error),
            };
            if lower.len() == 1 && upper.len() == 1 {
                bounds = Some(self.tuple(&[t.clone(), lower[0].clone(), upper[0].clone()])?);
                break;
            }
        }
        let bounds = bounds.ok_or_else(|| {
            unsolved.unwrap_or_else(|| {
                crate::Error::Unsupported("cannot access local variable 'bounds'".into())
            })
        })?;
        let def = self.linear_arbitrary_point(s, parameter)?;
        self.parametric_region(def.args().to_vec(), &[bounds])
    }
}

/// Sum a vector field's integrals over the geometric parametrizations. This
/// traversal used to live in the binding's vector_integrate adapter.
pub fn vector_integral_sum(c: &Context, field: &Expr, regions: &[Expr]) -> Result<Expr> {
    let mut result = c.zero();
    for region in regions {
        let value = c.parametric_integral(field, region)?;
        result = c.add([result, value])?;
    }
    Ok(result)
}
