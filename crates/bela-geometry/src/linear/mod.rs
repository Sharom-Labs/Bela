//! The linear entities (`sympy/geometry/line.py`): `Line`, `Ray` and
//! `Segment`, in 2-D, 3-D and n-D, as `Class(p1, p2)` nodes.
//!
//! - this module: the constructors;
//! - [`methods`]: the properties and methods;
//! - [`intersect`]: `intersection`, `projection` and what uses them.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod intersect;
pub mod methods;

use super::{
    GArg, GeomClass, Kw, class, is_geom, is_linear, kwarg, py_truthy, type_error, value_error,
};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};

use GeomClass as G;

/// `p1` and `p2` of a linear entity.
pub(crate) fn pts(l: &Expr) -> (&Expr, &Expr) {
    (&l.args()[0], &l.args()[1])
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LinearContext {
    /// `Line(*args, **kwargs)`.
    fn line_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr>;
    /// `Line2D(p1, pt=None, slope=None)`.
    fn line2d_new(&self, p1: &GArg, pt: &GArg, slope: &GArg) -> Result<Expr>;
    /// `Line3D(p1, pt=None, direction_ratio=())`.
    fn line3d_new(&self, p1: &GArg, pt: &GArg, dr: &GArg) -> Result<Expr>;
    /// `Ray(p1, p2=None, **kwargs)`.
    fn ray_new(&self, p1: &GArg, p2: &GArg, kw: &Kw) -> Result<Expr>;
    /// `Ray2D(p1, pt=None, angle=None)`.
    fn ray2d_new(&self, p1: &GArg, pt: &GArg, angle: &GArg) -> Result<Expr>;
    /// `Ray3D(p1, pt=None, direction_ratio=())`.
    fn ray3d_new(&self, p1: &GArg, pt: &GArg, dr: &GArg) -> Result<Expr>;
    /// `Segment(p1, p2)`.
    fn segment_new(&self, p1: &GArg, p2: &GArg) -> Result<Expr>;
    /// `Segment2D(p1, p2)`: the point when they are equal.
    fn segment2d_new(&self, p1: &GArg, p2: &GArg) -> Result<Expr>;
    /// `Segment3D(p1, p2)`: the point when they are equal.
    fn segment3d_new(&self, p1: &GArg, p2: &GArg) -> Result<Expr>;
}

impl LinearContext for crate::Context {
    fn line_new(&self, args: &[GArg], kw: &Kw) -> Result<Expr> {
        if args.len() == 1
            && let GArg::Expr(e) = &args[0]
            && !is_geom(e)
            && (crate::build::logic::is_expr(e)
                || matches!(e.node(), Node::Compound(Compound::Equality, _)))
        {
            return self.line_from_equation(e, kw);
        }
        if args.is_empty() {
            return Err(type_error("Line() takes at least 1 argument"));
        }
        let p1 = &args[0];
        let p2 = args.get(1).cloned().unwrap_or(GArg::None);
        let (p1, dim) = match p1 {
            GArg::Expr(e) if is_linear(e) => {
                if p2.truthy() {
                    return Err(value_error("If p1 is a LinearEntity, p2 must be None."));
                }
                (GArg::Expr(e.clone()), e.args()[0].args().len())
            }
            _ => {
                let p = self.to_point(p1, None)?;
                let d = p.args().len();
                (GArg::Expr(p), d)
            }
        };
        let p2 = if p2.is_none() {
            p2
        } else {
            GArg::Expr(self.to_point(&p2, None)?)
        };
        match dim {
            2 => self.line2d_new(&p1, &p2, &super::kwarg_or_none(kw, "slope")),
            3 => self.line3d_new(&p1, &p2, &super::kwarg_or_none(kw, "direction_ratio")),
            _ => {
                let (GArg::Expr(a), GArg::Expr(b)) = (&p1, &p2) else {
                    return Err(type_error("Line requires two points"));
                };
                self.linear_raw(G::Line, a, b)
            }
        }
    }
    fn line2d_new(&self, p1: &GArg, pt: &GArg, slope: &GArg) -> Result<Expr> {
        let (p1, pt) = match p1 {
            GArg::Expr(l) if is_linear(l) => {
                if !pt.is_none() {
                    return Err(value_error("When p1 is a LinearEntity, pt should be None"));
                }
                let v = self.normalize_dimension(l.args(), Some(2), None)?;
                (v[0].clone(), GArg::Expr(v[1].clone()))
            }
            _ => (self.to_point(p1, Some(2))?, pt.clone()),
        };
        let p2 = if !pt.is_none() && slope.is_none() {
            match self.to_point(&pt, Some(2)) {
                Err(
                    Error::Type(_)
                    | Error::RelationalTruth(_)
                    | Error::InvalidArgument(_)
                    | Error::NotImplemented(_),
                ) => {
                    return Err(value_error(
                        "\nThe 2nd argument was not a valid Point. If it was a slope,\nenter it with keyword \"slope\".",
                    ));
                }
                r => r?,
            }
        } else if !slope.is_none() && pt.is_none() {
            let slope = self.sympify_arg(slope)?;
            let (dx, dy) = if crate::assume::facts(&slope).finite() == Some(false) {
                (self.zero(), self.one())
            } else {
                (self.one(), slope)
            };
            self.pt_raw(vec![
                self.add([p1.args()[0].clone(), dx])?,
                self.add([p1.args()[1].clone(), dy])?,
            ])?
        } else {
            return Err(value_error(
                "A 2nd Point or keyword \"slope\" must be used.",
            ));
        };
        self.linear_raw(G::Line2D, &p1, &p2)
    }
    fn line3d_new(&self, p1: &GArg, pt: &GArg, dr: &GArg) -> Result<Expr> {
        let (p1, pt) = self.linear3d_args(
            p1,
            pt,
            dr,
            "if p1 is a LinearEntity, pt must be None.",
            "A 2nd Point or keyword \"direction_ratio\" must be used.",
        )?;
        self.linear3d_raw(G::Line3D, &p1, &pt)
    }
    fn ray_new(&self, p1: &GArg, p2: &GArg, kw: &Kw) -> Result<Expr> {
        let mut p1 = self.to_point(p1, None)?;
        let mut p2 = p2.clone();
        if !p2.is_none() {
            let q = self.to_point(&p2, None)?;
            let (a, b) = self.normalize2(&p1, &q)?;
            p1 = a;
            p2 = GArg::Expr(b);
        }
        match p1.args().len() {
            2 => self.ray2d_new(&GArg::Expr(p1), &p2, &super::kwarg_or_none(kw, "angle")),
            3 => self.ray3d_new(
                &GArg::Expr(p1),
                &p2,
                &super::kwarg_or_none(kw, "direction_ratio"),
            ),
            _ => {
                let GArg::Expr(b) = &p2 else {
                    return Err(type_error("Ray requires two points"));
                };
                self.linear_raw(G::Ray, &p1, b)
            }
        }
    }
    fn ray2d_new(&self, p1: &GArg, pt: &GArg, angle: &GArg) -> Result<Expr> {
        let p1 = self.to_point(p1, Some(2))?;
        let p2 = if !pt.is_none() && angle.is_none() {
            let p2 = match self.to_point(pt, Some(2)) {
                Err(
                    Error::Type(_)
                    | Error::RelationalTruth(_)
                    | Error::InvalidArgument(_)
                    | Error::NotImplemented(_),
                ) => {
                    return Err(value_error(
                        "\nThe 2nd argument was not a valid Point; if it was meant to be\nan angle it should be given with keyword \"angle\".",
                    ));
                }
                r => r?,
            };
            if p1 == p2 {
                return Err(value_error("A Ray requires two distinct points."));
            }
            p2
        } else if !angle.is_none() && pt.is_none() {
            self.ray2d_angle_point(&p1, &self.sympify_arg(angle)?)?
        } else {
            return Err(value_error(
                "A 2nd point or keyword \"angle\" must be used.",
            ));
        };
        self.linear_raw(G::Ray2D, &p1, &p2)
    }
    fn ray3d_new(&self, p1: &GArg, pt: &GArg, dr: &GArg) -> Result<Expr> {
        let (p1, pt) = self.linear3d_args(
            p1,
            pt,
            dr,
            "If p1 is a LinearEntity, pt must be None",
            "\nA 2nd Point or keyword \"direction_ratio\" must be used.",
        )?;
        self.linear3d_raw(G::Ray3D, &p1, &pt)
    }
    fn segment_new(&self, p1: &GArg, p2: &GArg) -> Result<Expr> {
        let a = self.to_point(p1, None)?;
        let b = self.to_point(p2, None)?;
        let (a, b) = self.normalize2(&a, &b)?;
        match a.args().len() {
            2 => self.segment2d_new(&GArg::Expr(a), &GArg::Expr(b)),
            3 => self.segment3d_new(&GArg::Expr(a), &GArg::Expr(b)),
            _ => self.linear_raw(G::Segment, &a, &b),
        }
    }
    fn segment2d_new(&self, p1: &GArg, p2: &GArg) -> Result<Expr> {
        let p1 = self.to_point(p1, Some(2))?;
        let p2 = self.to_point(p2, Some(2))?;
        if p1 == p2 {
            return Ok(p1);
        }
        self.linear_raw(G::Segment2D, &p1, &p2)
    }
    fn segment3d_new(&self, p1: &GArg, p2: &GArg) -> Result<Expr> {
        let p1 = self.to_point(p1, Some(3))?;
        let p2 = self.to_point(p2, Some(3))?;
        if p1 == p2 {
            return Ok(p1);
        }
        self.linear3d_raw(G::Segment3D, &p1, &p2)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LinearContextInternal {
    /// `LinearEntity.__new__(cls, p1, p2)` of two points.
    fn linear_raw(&self, g: GeomClass, p1: &Expr, p2: &Expr) -> Result<Expr>;
    /// `Line(equation, x=..., y=...)`.
    fn line_from_equation(&self, eq: &Expr, kw: &Kw) -> Result<Expr>;
    /// `find(x, equation)`: the free symbol named (or equal to) `x`.
    fn find_symbol(&self, x: &GArg, equation: &Expr) -> Result<Expr>;
    /// `Line(p1, p2)` of two points.
    fn line(&self, p1: &Expr, p2: &Expr) -> Result<Expr>;
    /// `Line(p, slope=m)`.
    fn line_slope(&self, p: &Expr, slope: &Expr) -> Result<Expr>;
    /// The points of `Line3D(...)` and `Ray3D(...)`.
    fn linear3d_args(
        &self,
        p1: &GArg,
        pt: &GArg,
        dr: &GArg,
        linear_msg: &str,
        missing_msg: &str,
    ) -> Result<(Expr, Expr)>;
    /// `LinearEntity3D.__new__(cls, p1, p2)`.
    fn linear3d_raw(&self, g: GeomClass, p1: &Expr, p2: &Expr) -> Result<Expr>;
    /// `Ray(p1, p2)` of two points.
    fn ray(&self, p1: &Expr, p2: &Expr) -> Result<Expr>;
    /// The second point of `Ray2D(p1, angle=angle)`.
    fn ray2d_angle_point(&self, p1: &Expr, angle: &Expr) -> Result<Expr>;
    /// `Segment(p1, p2)` of two points.
    fn segment(&self, p1: &Expr, p2: &Expr) -> Result<Expr>;
    /// `cls(p1, p2)` for a linear class (`other.__class__(p1, p2)`).
    fn linear_of_class(&self, g: GeomClass, p1: &Expr, p2: &Expr) -> Result<Expr>;
}

impl LinearContextInternal for crate::Context {
    fn linear_raw(&self, g: GeomClass, p1: &Expr, p2: &Expr) -> Result<Expr> {
        let v = self.normalize_dimension(&[p1.clone(), p2.clone()], None, None)?;
        if v[0] == v[1] {
            return Err(value_error(format!(
                "{}.__new__ requires two unique Points.",
                g.name()
            )));
        }
        if v[0].args().len() != v[1].args().len() {
            return Err(value_error(format!(
                "{}.__new__ requires two Points of equal dimension.",
                g.name()
            )));
        }
        Ok(self.geom(g, v))
    }
    fn line_from_equation(&self, eq: &Expr, kw: &Kw) -> Result<Expr> {
        let missing = self.uniquely_named_symbol("?", eq);
        let pick = |name: &str| -> Result<GArg> {
            if kw.is_empty() {
                return Ok(GArg::Str(name.into()));
            }
            Ok(kwarg(kw, name)
                .cloned()
                .unwrap_or(GArg::Expr(missing.clone())))
        };
        let (x, y) = (pick("x")?, pick("y")?);
        if kw.iter().any(|(k, _)| k != "x" && k != "y") {
            return Err(value_error("expecting only x and y as keywords"));
        }
        let equation = match eq.node() {
            Node::Compound(Compound::Equality, a) => self.sub(&a[0], &a[1])?,
            _ => eq.clone(),
        };
        let find_or_missing = |x: &GArg| match self.find_symbol(x, &equation) {
            Ok(s) => s,
            Err(_) => missing.clone(),
        };
        let (xs, ys) = (find_or_missing(&x), find_or_missing(&y));
        let Some(c) = self.linear_coeffs(&equation, &[xs.clone(), ys.clone()]) else {
            return Err(value_error(format!(
                "nonlinear term: {}",
                crate::display::to_str(&equation)
            )));
        };
        let (a, b, c) = (&c[0], &c[1], &c[2]);
        if py_truthy(b) {
            let p = self.tuple(&[self.zero(), self.neg(&self.div(c, b)?)?])?;
            let slope = self.neg(&self.div(a, b)?)?;
            return self.line2d_new(&GArg::Expr(p), &GArg::None, &GArg::Expr(slope));
        }
        if py_truthy(a) {
            let p = self.tuple(&[self.neg(&self.div(c, a)?)?, self.zero()])?;
            return self.line2d_new(&GArg::Expr(p), &GArg::None, &GArg::Expr(self.ginf()));
        }
        let mut missing_names = vec![];
        for (n, s) in [("x", &xs), ("y", &ys)] {
            if *s == missing {
                missing_names.push(format!("'{n}'"));
            }
        }
        Err(value_error(format!(
            "not found in equation: {{{}}}",
            missing_names.join(", ")
        )))
    }
    fn find_symbol(&self, x: &GArg, equation: &Expr) -> Result<Expr> {
        let free = self.free_symbols(equation);
        let xs: Vec<Expr> = free
            .iter()
            .filter(|s| match x {
                GArg::Str(n) => matches!(s.node(), Node::Symbol(sym) if sym.name() == n),
                GArg::Expr(e) => *s == e,
                _ => false,
            })
            .cloned()
            .collect();
        let name = super::point::arg_str(x);
        if xs.is_empty() {
            return Err(value_error(format!("could not find {name}")));
        }
        if xs.len() != 1 {
            return Err(value_error(format!("ambiguous {name}")));
        }
        Ok(xs[0].clone())
    }
    fn line(&self, p1: &Expr, p2: &Expr) -> Result<Expr> {
        self.line_new(&[GArg::Expr(p1.clone()), GArg::Expr(p2.clone())], &[])
    }
    fn line_slope(&self, p: &Expr, slope: &Expr) -> Result<Expr> {
        self.line2d_new(
            &GArg::Expr(p.clone()),
            &GArg::None,
            &GArg::Expr(slope.clone()),
        )
    }
    fn linear3d_args(
        &self,
        p1: &GArg,
        pt: &GArg,
        dr: &GArg,
        linear_msg: &str,
        missing_msg: &str,
    ) -> Result<(Expr, Expr)> {
        let (p1, pt) = match p1 {
            GArg::Expr(l) if class(l).is_some_and(|g| g.is_a("LinearEntity3D")) => {
                if !pt.is_none() {
                    return Err(value_error(linear_msg));
                }
                (l.args()[0].clone(), GArg::Expr(l.args()[1].clone()))
            }
            _ => (self.to_point(p1, Some(3))?, pt.clone()),
        };
        let dr = match dr {
            GArg::None => vec![],
            GArg::Seq(v) | GArg::List(v) => v
                .iter()
                .map(|a| self.sympify_arg(a))
                .collect::<Result<_>>()?,
            GArg::Expr(e) => e.args().to_vec(),
            GArg::Matrix(m) => m.data.clone(),
            _ => return Err(type_error("direction_ratio must be a sequence")),
        };
        let pt = if !pt.is_none() && dr.is_empty() {
            self.to_point(&pt, Some(3))?
        } else if dr.len() == 3 && pt.is_none() {
            self.pt3(
                (0..3)
                    .map(|i| self.add([p1.args()[i].clone(), dr[i].clone()]))
                    .collect::<Result<_>>()?,
            )?
        } else {
            return Err(value_error(missing_msg));
        };
        Ok((p1, pt))
    }
    fn linear3d_raw(&self, g: GeomClass, p1: &Expr, p2: &Expr) -> Result<Expr> {
        let p1 = self.as_point(p1, Some(3))?;
        let p2 = self.as_point(p2, Some(3))?;
        if p1 == p2 {
            return Err(value_error(format!(
                "{}.__new__ requires two unique Points.",
                g.name()
            )));
        }
        Ok(self.geom(g, vec![p1, p2]))
    }
    fn ray(&self, p1: &Expr, p2: &Expr) -> Result<Expr> {
        self.ray_new(&GArg::Expr(p1.clone()), &GArg::Expr(p2.clone()), &[])
    }
    fn ray2d_angle_point(&self, p1: &Expr, angle: &Expr) -> Result<Expr> {
        let pi = self.gpi();
        let mut p2 = None;
        let c = match self.pi_coeff_pub(angle) {
            Some(c) => {
                if let Some((p, q)) = c.as_number().and_then(crate::Number::as_fraction) {
                    let (p, q) = (p.to_i64(), q.to_i64());
                    let d = match (p, q) {
                        (Some(1), Some(2)) => Some([0, 1]),
                        (Some(3), Some(2)) => Some([0, -1]),
                        (Some(0), Some(1)) => Some([1, 0]),
                        (Some(1), Some(1)) => Some([-1, 0]),
                        _ => None,
                    };
                    if let Some(d) = d {
                        p2 = Some(self.padd(p1, &self.pt_ints(&d)?)?);
                    }
                }
                if p2.is_none() {
                    self.mul([c, pi.clone()])?
                } else {
                    c
                }
            }
            None => self.func(
                Func::Mod,
                &[angle.clone(), self.mul([self.integer(2), pi.clone()])?],
            )?,
        };
        if let Some(p2) = p2 {
            return Ok(p2);
        }
        let one = self.one();
        let three = self.integer(3);
        let m = self.div(&self.mul([self.integer(2), c.clone()])?, &pi)?;
        let left = self.gand(vec![self.glt(&one, &m)?, self.glt(&m, &three)?])?;
        let t = self.boolean(true);
        let m1 = self.func(Func::Mod, &[m.clone(), one.clone()])?;
        let inner_x = self.gpiecewise(vec![
            (self.zero(), self.geq(&m1, &self.zero())?),
            (one.clone(), t.clone()),
        ])?;
        let x = self.gpiecewise(vec![(self.integer(-1), left.clone()), (inner_x, t.clone())])?;
        let tan = self.func(Func::Tan, std::slice::from_ref(&c))?;
        let inner_y = self.gpiecewise(vec![
            (one.clone(), self.geq(&m, &one)?),
            (self.integer(-1), self.geq(&m, &three)?),
            (tan.clone(), t.clone()),
        ])?;
        let y = self.gpiecewise(vec![(self.neg(&tan)?, left), (inner_y, t)])?;
        self.padd(p1, &self.pt(vec![x, y])?)
    }
    fn segment(&self, p1: &Expr, p2: &Expr) -> Result<Expr> {
        self.segment_new(&GArg::Expr(p1.clone()), &GArg::Expr(p2.clone()))
    }
    fn linear_of_class(&self, g: GeomClass, p1: &Expr, p2: &Expr) -> Result<Expr> {
        let (a, b) = (GArg::Expr(p1.clone()), GArg::Expr(p2.clone()));
        match g {
            G::Line => self.line_new(&[a, b], &[]),
            G::Line2D => self.line2d_new(&a, &b, &GArg::None),
            G::Line3D => self.line3d_new(&a, &b, &GArg::None),
            G::Ray => self.ray_new(&a, &b, &[]),
            G::Ray2D => self.ray2d_new(&a, &b, &GArg::None),
            G::Ray3D => self.ray3d_new(&a, &b, &GArg::None),
            G::Segment => self.segment_new(&a, &b),
            G::Segment2D => self.segment2d_new(&a, &b),
            G::Segment3D => self.segment3d_new(&a, &b),
            _ => unreachable!("not a linear class"),
        }
    }
}
