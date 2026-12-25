use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointVectorsContext {
    /// `p.midpoint(q)`.
    fn point_midpoint(&self, p: &Expr, q: &GArg) -> Result<Expr>;
    /// `p.origin`.
    fn point_origin(&self, p: &Expr) -> Result<Expr>;
    /// `p.orthogonal_direction`.
    fn point_orthogonal_direction(&self, p: &Expr) -> Result<Expr>;
    /// `Point.project(a, b)`.
    fn point_project(&self, a: &GArg, b: &GArg) -> Result<Expr>;
    /// `Point3D.direction_ratio(point)`.
    fn point_direction_ratio(&self, p: &Expr, q: &Expr) -> Result<Vec<Expr>>;
    /// `Point3D.direction_cosine(point)`.
    fn point_direction_cosine(&self, p: &Expr, q: &Expr) -> Result<Vec<Expr>>;
}

impl PointVectorsContext for crate::Context {
    fn point_midpoint(&self, p: &Expr, q: &GArg) -> Result<Expr> {
        let q = self.to_point(q, None)?;
        let (s, q) = self.normalize2(p, &q)?;
        let v = coords(&s)
            .iter()
            .zip(coords(&q))
            .map(|(a, b)| self.gsimp(&self.mul([self.add([a.clone(), b.clone()])?, self.ghalf()])?))
            .collect::<Result<Vec<_>>>()?;
        self.pt(v)
    }
    fn point_origin(&self, p: &Expr) -> Result<Expr> {
        self.pt_raw(vec![self.zero(); coords(p).len()])
    }
    fn point_orthogonal_direction(&self, p: &Expr) -> Result<Expr> {
        let dim = self.ambient_dimension(p)?;
        let c = coords(p);
        let zeros = |n: usize| vec![self.zero(); n];
        if crate::assume::facts(&c[0]).zero() == Some(true) {
            let mut v = vec![self.one()];
            v.extend(zeros(dim - 1));
            return self.pt(v);
        }
        if crate::assume::facts(&c[1]).zero() == Some(true) {
            let mut v = vec![self.zero(), self.one()];
            v.extend(zeros(dim - 2));
            return self.pt(v);
        }
        let mut v = vec![self.neg(&c[1])?, c[0].clone()];
        v.extend(zeros(dim - 2));
        self.pt(v)
    }
    fn point_project(&self, a: &GArg, b: &GArg) -> Result<Expr> {
        let a = self.to_point(a, None)?;
        let b = self.to_point(b, None)?;
        let (a, b) = self.normalize2(&a, &b)?;
        if self.point_is_zero(&b) == Some(true) {
            return Err(value_error("Cannot project to the zero vector."));
        }
        let f = self.div(&self.pdot(&a, &b)?, &self.pdot(&b, &b)?)?;
        self.point_mul(&b, &f)
    }
    fn point_direction_ratio(&self, p: &Expr, q: &Expr) -> Result<Vec<Expr>> {
        if coords(p).len() < 3 || coords(q).len() < 3 {
            return Err(super::super::value_error("expecting two points in space"));
        }
        (0..3)
            .map(|i| self.sub(&q.args()[i], &p.args()[i]))
            .collect()
    }
    fn point_direction_cosine(&self, p: &Expr, q: &Expr) -> Result<Vec<Expr>> {
        let a = self.point_direction_ratio(p, q)?;
        let sq = a
            .iter()
            .map(|i| self.pow(i, &self.integer(2)))
            .collect::<Result<Vec<_>>>()?;
        let b = self.sqrt(&self.add(sq)?)?;
        (0..3)
            .map(|i| self.div(&self.sub(&q.args()[i], &p.args()[i])?, &b))
            .collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PointVectorsContextInternal {
    /// `Point.project` of points.
    fn project(&self, a: &Expr, b: &Expr) -> Result<Expr>;
}

impl PointVectorsContextInternal for crate::Context {
    fn project(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.point_project(&GArg::Expr(a.clone()), &GArg::Expr(b.clone()))
    }
}
