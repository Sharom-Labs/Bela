//! `Curve(Tuple(x(t), y(t)), Tuple(t, a, b))` (`sympy/geometry/curve.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::point::seq_items;
use super::{GArg, GeomClass, value_error};
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::matrix_data::Matrix;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CurveContext {
    /// `Curve(function, limits)`.
    fn curve_new(&self, function: &GArg, limits: &GArg) -> Result<Expr>;
    /// `c.free_symbols`.
    fn curve_free_symbols(&self, c: &Expr) -> Vec<Expr>;
    /// `c.arbitrary_point(parameter)`.
    fn curve_arbitrary_point(&self, c: &Expr, parameter: &GArg) -> Result<Expr>;
    /// `c.length`.
    fn curve_length(&self, c: &Expr) -> Result<Expr>;
    /// `c.plot_interval(parameter)`.
    fn curve_plot_interval(&self, c: &Expr, parameter: &GArg) -> Result<Vec<Expr>>;
    /// `c.rotate(angle, pt)`.
    fn curve_rotate(&self, c: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr>;
    /// `c.scale(x, y, pt)`.
    fn curve_scale(&self, c: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr>;
    /// `c.translate(x, y)`.
    fn curve_translate(&self, c: &Expr, x: &Expr, y: &Expr) -> Result<Expr>;
}

impl CurveContext for crate::Context {
    fn curve_new(&self, function: &GArg, limits: &GArg) -> Result<Expr> {
        let f = seq_items(function)
            .filter(|v| v.len() == 2)
            .ok_or_else(|| {
                value_error(format!(
                    "Function argument should be (x(t), y(t)) but got {}",
                    super::point::arg_str(function)
                ))
            })?;
        let l = seq_items(limits).filter(|v| v.len() == 3).ok_or_else(|| {
            value_error(format!(
                "Limit argument should be (t, tmin, tmax) but got {}",
                super::point::arg_str(limits)
            ))
        })?;
        let f = f
            .iter()
            .map(|a| self.sympify_arg(a))
            .collect::<Result<Vec<_>>>()?;
        let l = l
            .iter()
            .map(|a| self.sympify_arg(a))
            .collect::<Result<Vec<_>>>()?;
        Ok(self.geom(GeomClass::Curve, vec![self.tuple(&f)?, self.tuple(&l)?]))
    }
    fn curve_free_symbols(&self, c: &Expr) -> Vec<Expr> {
        let (f, l) = Self::curve_parts(c);
        let mut out: Vec<Expr> = vec![];
        for a in f.iter().chain(&l[1..]) {
            for s in self.free_symbols(a).iter() {
                if *s != l[0] && !out.contains(s) {
                    out.push(s.clone());
                }
            }
        }
        out
    }
    fn curve_arbitrary_point(&self, c: &Expr, parameter: &GArg) -> Result<Expr> {
        let (f, l) = Self::curve_parts(c);
        if parameter.is_none() {
            return self.pt(f.to_vec());
        }
        let tnew = self.curve_symbol(c, parameter)?;
        let t = &l[0];
        let name = |e: &Expr| match e.node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => String::new(),
        };
        if name(&tnew) != name(t)
            && self
                .curve_free_symbols(c)
                .iter()
                .any(|s| name(s) == name(&tnew))
        {
            return Err(value_error(format!(
                "Symbol {} already appears in object and cannot be used as a parameter.",
                name(&tnew)
            )));
        }
        let v = f
            .iter()
            .map(|w| self.gsubs(w, t, &tnew))
            .collect::<Result<Vec<_>>>()?;
        self.pt(v)
    }
    fn curve_length(&self, c: &Expr) -> Result<Expr> {
        let (f, l) = Self::curve_parts(c);
        let two = self.integer(2);
        let sq = f
            .iter()
            .map(|g| self.pow(&self.diff1(g, &l[0])?, &two))
            .collect::<Result<Vec<_>>>()?;
        let integrand = self.sqrt(&self.add(sq)?)?;
        self.integrate_limits(&integrand, &[c.args()[1].clone()])
    }
    fn curve_plot_interval(&self, c: &Expr, parameter: &GArg) -> Result<Vec<Expr>> {
        let (_, l) = Self::curve_parts(c);
        let t = self.curve_symbol(c, parameter)?;
        Ok(vec![t, l[1].clone(), l[2].clone()])
    }
    fn curve_rotate(&self, c: &Expr, angle: &Expr, pt: &GArg) -> Result<Expr> {
        let pt = if pt.truthy() {
            self.point_neg(&self.to_point(pt, Some(2))?)?
        } else {
            self.pt_ints(&[0, 0])?
        };
        let rv = self.curve_translate(c, &pt.args()[0], &pt.args()[1])?;
        let (f, _) = Self::curve_parts(&rv);
        let row = Matrix::new(1, 3, vec![f[0].clone(), f[1].clone(), self.zero()]);
        let r = self.matrix_mul(&row, &self.rot_axis3(angle)?);
        let func = self.tuple(&r.data[..2])?;
        let rv = self.curve_new(&GArg::Expr(func), &GArg::Expr(c.args()[1].clone()))?;
        let pt = self.point_neg(&pt)?;
        self.curve_translate(&rv, &pt.args()[0], &pt.args()[1])
    }
    fn curve_scale(&self, c: &Expr, x: &Expr, y: &Expr, pt: &GArg) -> Result<Expr> {
        if pt.truthy() {
            return self.scale_about(c, x, y, pt);
        }
        let (f, _) = Self::curve_parts(c);
        let func = self.tuple(&[
            self.mul([f[0].clone(), x.clone()])?,
            self.mul([f[1].clone(), y.clone()])?,
        ])?;
        self.curve_new(&GArg::Expr(func), &GArg::Expr(c.args()[1].clone()))
    }
    fn curve_translate(&self, c: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        let (f, _) = Self::curve_parts(c);
        let func = self.tuple(&[
            self.add([f[0].clone(), x.clone()])?,
            self.add([f[1].clone(), y.clone()])?,
        ])?;
        self.curve_new(&GArg::Expr(func), &GArg::Expr(c.args()[1].clone()))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CurveContextInternal {
    fn curve_parts(c: &Expr) -> (&[Expr], &[Expr]);
    /// `_symbol(parameter, c.parameter, real=True)`.
    fn curve_symbol(&self, c: &Expr, parameter: &GArg) -> Result<Expr>;
    /// `rot_axis3(theta)`.
    fn rot_axis3(&self, theta: &Expr) -> Result<Matrix>;
}

impl CurveContextInternal for crate::Context {
    fn curve_parts(c: &Expr) -> (&[Expr], &[Expr]) {
        (c.args()[0].args(), c.args()[1].args())
    }
    fn curve_symbol(&self, c: &Expr, parameter: &GArg) -> Result<Expr> {
        let t = &c.args()[1].args()[0];
        if let GArg::Str(s) = parameter
            && matches!(t.node(), Node::Symbol(sym) if sym.name() == s)
        {
            return Ok(t.clone());
        }
        self.real_symbol(parameter, "t")
    }
    fn rot_axis3(&self, theta: &Expr) -> Result<Matrix> {
        let ct = self.func(Func::Cos, std::slice::from_ref(theta))?;
        let st = self.func(Func::Sin, std::slice::from_ref(theta))?;
        let (z, o) = (self.zero(), self.one());
        Ok(Matrix::new(
            3,
            3,
            vec![
                ct.clone(),
                st.clone(),
                z.clone(),
                self.neg(&st)?,
                ct,
                z.clone(),
                z.clone(),
                z,
                o,
            ],
        ))
    }
}
