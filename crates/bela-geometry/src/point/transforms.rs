use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PointTransformsContext {
    /// `Point2D.rotate(angle, pt)`.
    fn point2d_rotate(&self, p: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr>;
    /// `Point2D.scale(x, y, pt)`.
    fn point2d_scale(&self, p: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr>;
    /// `Point2D.translate(x, y)`.
    fn point2d_translate(&self, p: &Expr, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `Point2D.transform(matrix)` / `Point3D.transform(matrix)`.
    fn point_transform(&self, p: &Expr, m: &GArg) -> Result<Expr>;
    /// `Point3D.scale(x, y, z, pt)`.
    fn point3d_scale(&self, p: &Expr, f: [&Expr; 3], pt: &GArg) -> Result<Expr>;
    /// `Point3D.translate(x, y, z)`.
    fn point3d_translate(&self, p: &Expr, d: [&Expr; 3]) -> Result<Expr>;
}

impl PointTransformsContext for crate::Context {
    fn point2d_rotate(&self, p: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr> {
        let c = self.func(Func::Cos, std::slice::from_ref(angle))?;
        let s = self.func(Func::Sin, std::slice::from_ref(angle))?;
        let mut rv = p.clone();
        let pt = if pt.is_none() {
            None
        } else {
            Some(self.to_point(pt, Some(2))?)
        };
        if let Some(pt) = &pt {
            rv = self.psub(&rv, pt)?;
        }
        let (x, y) = (&rv.args()[0], &rv.args()[1]);
        let nx = self.sub(
            &self.mul([c.clone(), x.clone()])?,
            &self.mul([s.clone(), y.clone()])?,
        )?;
        let ny = self.add([self.mul([s, x.clone()])?, self.mul([c, y.clone()])?])?;
        rv = self.pt(vec![nx, ny])?;
        if let Some(pt) = &pt {
            rv = self.padd(&rv, pt)?;
        }
        Ok(rv)
    }
    fn point2d_scale(&self, p: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr> {
        if pt.truthy() {
            let pt = self.to_point(pt, Some(2))?;
            let neg = self.point_neg(&pt)?;
            let t = self.point2d_translate(p, &neg.args()[0], &neg.args()[1])?;
            let s = self.point2d_scale(&t, x, y, &GArg::None)?;
            return self.point2d_translate(&s, &pt.args()[0], &pt.args()[1]);
        }
        self.pt(vec![
            self.mul([p.args()[0].clone(), x.clone()])?,
            self.mul([p.args()[1].clone(), y.clone()])?,
        ])
    }
    fn point2d_translate(&self, p: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        self.pt(vec![
            self.add([p.args()[0].clone(), x.clone()])?,
            self.add([p.args()[1].clone(), y.clone()])?,
        ])
    }
    fn point_transform(&self, p: &Expr, m: &GArg) -> Result<Expr> {
        let n = p.args().len();
        let three = n == 3;
        let size = if three { 4 } else { 3 };
        let m = match m {
            GArg::Matrix(m) if m.rows == size && m.cols == size => m.clone(),
            _ => {
                return Err(value_error(format!(
                    "matrix must be a {size}x{size} matrix"
                )));
            }
        };
        let m = if three { m.transpose() } else { m };
        let mut row = p.args().to_vec();
        row.push(self.one());
        let r = self.matrix_mul(&Matrix::new(1, size, row), &m);
        let v = r.data[..n].to_vec();
        if three {
            self.gpoint_new(
                &[GArg::Seq(v.into_iter().map(GArg::Expr).collect())],
                &PointKw::dim(3),
            )
        } else {
            self.pt(v)
        }
    }
    fn point3d_scale(&self, p: &Expr, f: [&Expr; 3], pt: &GArg) -> Result<Expr> {
        if pt.truthy() {
            let pt = self.to_point(pt, Some(3))?;
            let neg = self.point_neg(&pt)?;
            let t = self.point3d_translate(p, [&neg.args()[0], &neg.args()[1], &neg.args()[2]])?;
            let s = self.point3d_scale(&t, f, &GArg::None)?;
            return self.point3d_translate(&s, [&pt.args()[0], &pt.args()[1], &pt.args()[2]]);
        }
        let v = (0..3)
            .map(|i| self.mul([p.args()[i].clone(), f[i].clone()]))
            .collect::<Result<Vec<_>>>()?;
        self.pt3(v)
    }
    fn point3d_translate(&self, p: &Expr, d: [&Expr; 3]) -> Result<Expr> {
        let v = (0..3)
            .map(|i| self.add([p.args()[i].clone(), d[i].clone()]))
            .collect::<Result<Vec<_>>>()?;
        self.pt3(v)
    }
}
