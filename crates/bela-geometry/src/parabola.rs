//! `Parabola(focus, directrix)` (`sympy/geometry/parabola.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{GArg, GeomClass, class, type_error, value_error};
use crate::error::Result;
use crate::expr::{Expr, Func};

use GeomClass as G;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ParabolaContext {
    /// `Parabola(focus=None, directrix=None)`.
    fn parabola_new(&self, focus: &GArg, directrix: &GArg) -> Result<Expr>;
    /// `p.axis_of_symmetry`.
    fn parabola_axis_of_symmetry(&self, p: &Expr) -> Result<Expr>;
    /// `p.equation(x, y)`.
    fn parabola_equation(&self, p: &Expr, x: &GArg, y: &GArg) -> Result<Expr>;
    /// `p.focal_length`.
    fn parabola_focal_length(&self, p: &Expr) -> Result<Expr>;
    /// `p.p_parameter`.
    fn parabola_p_parameter(&self, p: &Expr) -> Result<Expr>;
    /// `p.vertex`.
    fn parabola_vertex(&self, p: &Expr) -> Result<Expr>;
    /// `p.intersection(o)`.
    fn parabola_intersection(&self, p: &Expr, o: &Expr) -> Result<Vec<Expr>>;
}

impl ParabolaContext for crate::Context {
    fn parabola_new(&self, focus: &GArg, directrix: &GArg) -> Result<Expr> {
        let focus = if focus.truthy() {
            self.to_point(focus, Some(2))?
        } else {
            self.pt_ints(&[0, 0])?
        };
        let directrix = self.line_new(std::slice::from_ref(directrix), &[])?;
        if self.linear_contains(&directrix, &GArg::Expr(focus.clone()))? {
            return Err(value_error("The focus must not be a point of directrix"));
        }
        Ok(self.geom(G::Parabola, vec![focus, directrix]))
    }
    fn parabola_axis_of_symmetry(&self, p: &Expr) -> Result<Expr> {
        self.linear_perpendicular_line(Self::directrix(p), &GArg::Expr(Self::focus(p).clone()))
    }
    fn parabola_equation(&self, p: &Expr, x: &GArg, y: &GArg) -> Result<Expr> {
        let x = self.real_symbol(x, "x")?;
        let y = self.real_symbol(y, "y")?;
        self.parabola_equation_xy(p, &x, &y)
    }
    fn parabola_focal_length(&self, p: &Expr) -> Result<Expr> {
        let d = self.linear_distance(Self::directrix(p), &GArg::Expr(Self::focus(p).clone()))?;
        self.div(&d, &self.integer(2))
    }
    fn parabola_p_parameter(&self, p: &Expr) -> Result<Expr> {
        let d = Self::directrix(p);
        let f = Self::focus(p);
        let m = self.linear_slope(d)?;
        let s = if m == self.ginf() {
            let x = self.line_coefficients(d)?[2].clone();
            self.add([f.args()[0].clone(), x])?
        } else if m.is_zero() {
            let y = self.line_coefficients(d)?[2].clone();
            self.add([f.args()[1].clone(), y])?
        } else {
            let q = self.linear_projection(d, &GArg::Expr(f.clone()))?;
            self.sub(&f.args()[0], &q.args()[0])?
        };
        let sign = self.func(Func::Sign, &[s])?;
        self.mul([sign, self.parabola_focal_length(p)?])
    }
    fn parabola_vertex(&self, p: &Expr) -> Result<Expr> {
        let f = Self::focus(p);
        let m = self.linear_slope(Self::directrix(p))?;
        if m == self.ginf() {
            return self.pt(vec![
                self.sub(&f.args()[0], &self.parabola_p_parameter(p)?)?,
                f.args()[1].clone(),
            ]);
        }
        if m.is_zero() {
            return self.pt(vec![
                f.args()[0].clone(),
                self.sub(&f.args()[1], &self.parabola_p_parameter(p)?)?,
            ]);
        }
        let axis = self.parabola_axis_of_symmetry(p)?;
        Ok(self.parabola_intersection(p, &axis)?[0].clone())
    }
    fn parabola_intersection(&self, p: &Expr, o: &Expr) -> Result<Vec<Expr>> {
        let x = self.real_symbol(&GArg::None, "x")?;
        let y = self.real_symbol(&GArg::None, "y")?;
        let peq = self.parabola_equation_xy(p, &x, &y)?;
        let xy = [x.clone(), y.clone()];
        let ordered_points = |sols: Vec<Vec<Expr>>| -> Result<Vec<Expr>> {
            let mut v = sols
                .into_iter()
                .map(|s| self.pt(s))
                .collect::<Result<Vec<_>>>()?;
            crate::order::ordered(&mut v);
            Ok(v)
        };
        match class(o) {
            Some(G::Parabola) => {
                if o == p {
                    return Ok(vec![o.clone()]);
                }
                let oeq = self.parabola_equation_xy(o, &x, &y)?;
                ordered_points(self.solve_set(vec![peq, oeq], &xy)?)
            }
            Some(G::Point2D) => {
                let s = self.gsubs(&self.gsubs(&peq, &x, &o.args()[0])?, &y, &o.args()[1])?;
                if self.gsimp(&s)?.is_zero() {
                    Ok(vec![o.clone()])
                } else {
                    Ok(vec![])
                }
            }
            Some(G::Segment2D | G::Ray2D) => {
                let line = self.line2d_new(
                    &GArg::Expr(o.args()[0].clone()),
                    &GArg::Expr(o.args()[1].clone()),
                    &GArg::None,
                )?;
                let leq = self.line_equation_xy(&line, &x, &y)?;
                let mut out = vec![];
                for s in self.solve_set(vec![peq, leq], &xy)? {
                    let q = self.gpoint_new(
                        &[GArg::Seq(s.into_iter().map(GArg::Expr).collect())],
                        &super::point::PointKw::dim(2),
                    )?;
                    if self.linear_in(o, &q)? {
                        out.push(q);
                    }
                }
                crate::order::ordered(&mut out);
                Ok(out)
            }
            Some(G::Line2D) => {
                let leq = self.line_equation_xy(o, &x, &y)?;
                ordered_points(self.solve_set(vec![peq, leq], &xy)?)
            }
            Some(G::Ellipse | G::Circle) => {
                let oeq = self.ellipse_equation_xy(o, &x, &y, None)?;
                ordered_points(self.solve_set(vec![peq, oeq], &xy)?)
            }
            Some(g) if g.is_a("LinearEntity3D") => Err(type_error(
                "Entity must be two dimensional, not three dimensional",
            )),
            _ => Err(type_error("Wrong type of argument were put")),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ParabolaContextInternal {
    fn focus(p: &Expr) -> &Expr;
    fn directrix(p: &Expr) -> &Expr;
    fn parabola_equation_xy(&self, p: &Expr, x: &Expr, y: &Expr) -> Result<Expr>;
}

impl ParabolaContextInternal for crate::Context {
    fn focus(p: &Expr) -> &Expr {
        &p.args()[0]
    }
    fn directrix(p: &Expr) -> &Expr {
        &p.args()[1]
    }
    fn parabola_equation_xy(&self, p: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        let d = Self::directrix(p);
        let m = self.linear_slope(d)?;
        let two = self.integer(2);
        let four = self.integer(4);
        let (t1, t2) = if m == self.ginf() {
            let v = self.parabola_vertex(p)?;
            (
                self.mul([
                    self.mul([four, self.parabola_p_parameter(p)?])?,
                    self.sub(x, &v.args()[0])?,
                ])?,
                self.pow(&self.sub(y, &v.args()[1])?, &two)?,
            )
        } else if m.is_zero() {
            let v = self.parabola_vertex(p)?;
            (
                self.mul([
                    self.mul([four, self.parabola_p_parameter(p)?])?,
                    self.sub(y, &v.args()[1])?,
                ])?,
                self.pow(&self.sub(x, &v.args()[0])?, &two)?,
            )
        } else {
            let f = Self::focus(p);
            let (a, b) = (&f.args()[0], &f.args()[1]);
            let co = self.line_coefficients(d)?;
            let (c, dd) = (&co[0], &co[1]);
            let t1 = self.add([
                self.pow(&self.sub(x, a)?, &two)?,
                self.pow(&self.sub(y, b)?, &two)?,
            ])?;
            let t2 = self.div(
                &self.pow(&self.line_equation_xy(d, x, y)?, &two)?,
                &self.add([self.pow(c, &two)?, self.pow(dd, &two)?])?,
            )?;
            (t1, t2)
        };
        self.sub(&t1, &t2)
    }
}
