use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointRelationsContext {
    /// `p.equals(other)`.
    fn point_equals(&self, p: &Expr, other: &GArg) -> Result<bool>;
    /// `p.intersection(other)`.
    fn point_intersection(&self, p: &Expr, other: &GArg) -> Result<Vec<Expr>>;
    /// `Point.intersection` (`three`: `Point3D.intersection`).
    fn point_intersection_as(&self, p: &Expr, other: &GArg, three: bool) -> Result<Vec<Expr>>;
    /// `Point.is_collinear(*points)` (the first is `self`).
    fn point_is_collinear(&self, points: &[GArg]) -> Result<bool>;
    /// `Point.affine_rank(*points)` of points (`-1` for none).
    fn affine_rank(&self, points: &[Expr]) -> Result<i64>;
    /// `Point.affine_rank(*args)` of arguments.
    fn affine_rank_args(&self, args: &[GArg]) -> Result<i64>;
    /// `cls.are_coplanar(*points)`, `dim` the class's `_ambient_dimension`.
    fn point_are_coplanar(&self, points: &[GArg], dim: Option<usize>) -> Result<bool>;
    /// `Point.is_concyclic(*points)`.
    fn point_is_concyclic(&self, points: &[GArg]) -> Result<bool>;
    /// `p.is_scalar_multiple(q)`.
    fn point_is_scalar_multiple(&self, p: &Expr, q: &GArg) -> Result<bool>;
    /// `p.is_zero`.
    fn point_is_zero(&self, p: &Expr) -> Option<bool>;
}

impl PointRelationsContext for crate::Context {
    fn point_equals(&self, p: &Expr, other: &GArg) -> Result<bool> {
        let GArg::Expr(o) = other else {
            return Ok(false);
        };
        if !is_point(o) || o.args().len() != p.args().len() {
            return Ok(false);
        }
        for (a, b) in coords(p).iter().zip(coords(o)) {
            if self.equals(a, b)? != Some(true) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn point_intersection(&self, p: &Expr, other: &GArg) -> Result<Vec<Expr>> {
        self.point_intersection_as(p, other, class(p) == Some(GeomClass::Point3D))
    }
    fn point_intersection_as(&self, p: &Expr, other: &GArg, three: bool) -> Result<Vec<Expr>> {
        let other = match other {
            GArg::Expr(e) if is_geom(e) => e.clone(),
            _ => self.to_point(other, if three { Some(3) } else { None })?,
        };
        if three {
            if class(&other) == Some(GeomClass::Point3D) {
                return Ok(if *p == other { vec![p.clone()] } else { vec![] });
            }
            return self.entity_intersection(&other, &GArg::Expr(p.clone()));
        }
        if is_point(&other) {
            if *p == other {
                return Ok(vec![p.clone()]);
            }
            let (p1, p2) = self.normalize2(p, &other)?;
            if p1 == *p && p1 == p2 {
                return Ok(vec![p.clone()]);
            }
            return Ok(vec![]);
        }
        self.entity_intersection(&other, &GArg::Expr(p.clone()))
    }
    fn point_is_collinear(&self, points: &[GArg]) -> Result<bool> {
        let pts = self.unique_points(points, None)?;
        Ok(self.affine_rank(&pts)? <= 1)
    }
    fn affine_rank(&self, points: &[Expr]) -> Result<i64> {
        if points.is_empty() {
            return Ok(-1);
        }
        let points = self.normalize_dimension(points, None, None)?;
        let origin = &points[0];
        let rows = points[1..]
            .iter()
            .map(|p| self.psub(p, origin))
            .collect::<Result<Vec<_>>>()?;
        if rows.is_empty() {
            return Ok(0);
        }
        let n = rows[0].args().len();
        let data: Vec<Expr> = rows.iter().flat_map(|r| r.args().to_vec()).collect();
        let m = Matrix::new(rows.len(), n, data);
        let r = self
            .matrix_rank_with(&m, &mut NearZero { c: self })
            .map_err(Error::from)?;
        Ok(r as i64)
    }
    fn affine_rank_args(&self, args: &[GArg]) -> Result<i64> {
        if args.is_empty() {
            return Ok(-1);
        }
        let pts = args
            .iter()
            .map(|a| self.to_point(a, None))
            .collect::<Result<Vec<_>>>()?;
        self.affine_rank(&pts)
    }
    fn point_are_coplanar(&self, points: &[GArg], dim: Option<usize>) -> Result<bool> {
        if points.len() <= 1 {
            return Ok(true);
        }
        let pts = points
            .iter()
            .map(|a| self.to_point(a, None))
            .collect::<Result<Vec<_>>>()?;
        let pts = self.normalize_dimension(&pts, dim, None)?;
        if self.ambient_dimension(&pts[0])? == 2 {
            return Ok(true);
        }
        Ok(self.affine_rank(&uniq(pts))? <= 2)
    }
    fn point_is_concyclic(&self, points: &[GArg]) -> Result<bool> {
        let pts = self.unique_points(points, None)?;
        if self.affine_rank(&pts)? > 2 {
            return Ok(false);
        }
        let origin = pts[0].clone();
        let pts = pts
            .iter()
            .map(|p| self.psub(p, &origin))
            .collect::<Result<Vec<_>>>()?;
        let n = origin.args().len();
        let mut data = vec![];
        for p in &pts {
            data.extend(p.args().iter().cloned());
            data.push(self.pdot(p, p)?);
        }
        let m = Matrix::new(pts.len(), n + 1, data);
        let (_, pivots) = self.matrix_rref(&m, true)?;
        Ok(!pivots.contains(&n))
    }
    fn point_is_scalar_multiple(&self, p: &Expr, q: &GArg) -> Result<bool> {
        let q = self.to_point(q, None)?;
        let (s, o) = self.normalize2(p, &q)?;
        if self.ambient_dimension(&s)? == 2 {
            let (x1, y1, x2, y2) = (&s.args()[0], &s.args()[1], &o.args()[0], &o.args()[1]);
            let d = self.sub(
                &self.mul([x1.clone(), y2.clone()])?,
                &self.mul([x2.clone(), y1.clone()])?,
            )?;
            if self.equals(&d, &self.zero())?.is_none() {
                return Err(undecidable(format!(
                    "\nCannot determine if {} is a scalar multiple of\n{}",
                    crate::display::to_str(&s),
                    crate::display::to_str(&o)
                )));
            }
        }
        let n = s.args().len();
        let mut data = s.args().to_vec();
        data.extend(o.args().iter().cloned());
        let m = Matrix::new(2, n, data);
        Ok(self.matrix_rank(&m)? < 2)
    }
    fn point_is_zero(&self, p: &Expr) -> Option<bool> {
        let nonzero: Vec<Option<bool>> = coords(p)
            .iter()
            .map(|x| crate::assume::facts(x).nonzero())
            .collect();
        if nonzero.contains(&Some(true)) {
            return Some(false);
        }
        if nonzero.contains(&None) {
            return None;
        }
        Some(true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PointRelationsContextInternal {
    /// `[Point(i) for i in points]`, normalized, without duplicates.
    fn unique_points(&self, points: &[GArg], dim: Option<usize>) -> Result<Vec<Expr>>;
    /// `Point.is_collinear` of points.
    fn collinear(&self, points: &[Expr]) -> Result<bool>;
}

impl PointRelationsContextInternal for crate::Context {
    fn unique_points(&self, points: &[GArg], dim: Option<usize>) -> Result<Vec<Expr>> {
        let pts = points
            .iter()
            .map(|a| self.to_point(a, None))
            .collect::<Result<Vec<_>>>()?;
        let pts = self.normalize_dimension(&pts, dim, None)?;
        Ok(uniq(pts))
    }
    fn collinear(&self, points: &[Expr]) -> Result<bool> {
        let args: Vec<GArg> = points.iter().cloned().map(GArg::Expr).collect();
        self.point_is_collinear(&args)
    }
}
