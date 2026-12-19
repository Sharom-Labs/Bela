use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointMetricsContext {
    /// `abs(p)`: the distance to the origin.
    fn point_abs(&self, p: &Expr) -> Result<Expr>;
    /// `p.distance(other)`.
    fn point_distance(&self, p: &Expr, other: &GArg) -> Result<Expr>;
    /// `p.dot(q)`.
    fn point_dot(&self, p: &Expr, q: &GArg) -> Result<Expr>;
    /// `p.taxicab_distance(q)`.
    fn point_taxicab_distance(&self, p: &Expr, q: &GArg) -> Result<Expr>;
    /// `p.canberra_distance(q)`.
    fn point_canberra_distance(&self, p: &Expr, q: &GArg) -> Result<Expr>;
    /// `p.unit`.
    fn point_unit(&self, p: &Expr) -> Result<Expr>;
}

impl PointMetricsContext for crate::Context {
    fn point_abs(&self, p: &Expr) -> Result<Expr> {
        let origin = self.pt(vec![self.zero(); coords(p).len()])?;
        self.point_distance(&origin, &GArg::Expr(p.clone()))
    }
    fn point_distance(&self, p: &Expr, other: &GArg) -> Result<Expr> {
        let other = match other {
            GArg::Expr(e) if is_geom(e) => e.clone(),
            _ => match self.to_point(other, Some(self.ambient_dimension(p)?)) {
                Err(Error::Type(_) | Error::RelationalTruth(_)) => {
                    return Err(type_error(format!(
                        "not recognized as a GeometricEntity: <class '{}'>",
                        other.type_name()
                    )));
                }
                r => r?,
            },
        };
        if is_point(&other) {
            let (s, q) = self.normalize2(p, &other)?;
            let terms = coords(&s)
                .iter()
                .zip(coords(&q))
                .map(|(a, b)| self.pow(&self.sub(a, b)?, &self.integer(2)))
                .collect::<Result<Vec<_>>>()?;
            return self.sqrt(&self.add(terms)?);
        }
        match class(&other) {
            Some(g) if super::super::call::has_distance(g) => {
                self.entity_distance(&other, &GArg::Expr(p.clone()))
            }
            _ => Err(type_error(format!(
                "distance between Point and <class '{}'> is not defined",
                crate::order::class_name(&other)
            ))),
        }
    }
    fn point_dot(&self, p: &Expr, q: &GArg) -> Result<Expr> {
        let items = match seq_items(q) {
            Some(v) => v,
            None => {
                let q = self.to_point(q, None)?;
                q.args().iter().cloned().map(GArg::Expr).collect()
            }
        };
        let terms = coords(p)
            .iter()
            .zip(&items)
            .map(|(a, b)| self.mul([a.clone(), self.sympify_arg(b)?]))
            .collect::<Result<Vec<_>>>()?;
        self.add(terms)
    }
    fn point_taxicab_distance(&self, p: &Expr, q: &GArg) -> Result<Expr> {
        let q = self.to_point(q, None)?;
        let (s, q) = self.normalize2(p, &q)?;
        let v = coords(&s)
            .iter()
            .zip(coords(&q))
            .map(|(a, b)| self.gabs(&self.sub(a, b)?))
            .collect::<Result<Vec<_>>>()?;
        self.add(v)
    }
    fn point_canberra_distance(&self, p: &Expr, q: &GArg) -> Result<Expr> {
        let q = self.to_point(q, None)?;
        let (s, q) = self.normalize2(p, &q)?;
        if self.point_is_zero(p) == Some(true) && self.point_is_zero(&q) == Some(true) {
            return Err(value_error("Cannot project to the zero vector."));
        }
        let v = coords(&s)
            .iter()
            .zip(coords(&q))
            .map(|(a, b)| {
                self.div(
                    &self.gabs(&self.sub(a, b)?)?,
                    &self.add([self.gabs(a)?, self.gabs(b)?])?,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        self.add(v)
    }
    fn point_unit(&self, p: &Expr) -> Result<Expr> {
        self.point_div(p, &self.point_abs(p)?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PointMetricsContextInternal {
    /// `p.dot(q)` of two points.
    fn pdot(&self, p: &Expr, q: &Expr) -> Result<Expr>;
}

impl PointMetricsContextInternal for crate::Context {
    fn pdot(&self, p: &Expr, q: &Expr) -> Result<Expr> {
        self.point_dot(p, &GArg::Expr(q.clone()))
    }
}
