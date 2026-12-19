//! `best_origin` and `point_sort` of `sympy.integrals.intpoly`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;

use super::helpers::is_polygon;
use super::pyval::{Cmp, Pv};
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::order::sympy_args;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntpolyOriginContext {
    /// `best_origin(a, b, lineseg, expr)`: the point of the segment (on the
    /// hyperplane `a.x = b`) that makes the inner product with the gradient
    /// of `expr` of least degree.
    fn ip_best_origin(&self, a: &Pv, b: &Pv, lineseg: &Pv, expr: &Pv) -> Result<Pv>;
    /// `point_sort(poly, normal, clockwise)`: the vertices of a polygon (or
    /// the points given) sorted around their centre.
    fn ip_point_sort(&self, poly: &Pv, normal: &Pv, clockwise: &Pv) -> Result<Pv>;
}

impl IntpolyOriginContext for crate::Context {
    fn ip_best_origin(&self, a: &Pv, b: &Pv, lineseg: &Pv, expr: &Pv) -> Result<Pv> {
        let first = self.ip_points(lineseg)?.remove(0);
        let ab = self.pv_unpack(&first, 2)?;
        let start = || Pv::Tuple(ab.clone());
        let x_cut = |s: &Self| s.ip_axis_cut(lineseg, 1);
        let y_cut = |s: &Self| s.ip_axis_cut(lineseg, 0);
        let zero = Pv::E(self.zero());
        let gens = self.ip_gens(2);
        let mut power_gens: Vec<(Expr, Pv)> =
            gens.iter().map(|g| (g.clone(), zero.clone())).collect();
        let a0 = self.pv_index(a, 0)?;
        let a1 = || self.pv_index(a, 1);
        if self.pv_eq(&a0, &Pv::int(0))? {
            if self.pv_truthy(&y_cut(self)?)? {
                return Ok(Pv::Tuple(vec![zero, self.pv_div(b, &a1()?)?]));
            }
            return Ok(start());
        } else if self.pv_eq(&a1()?, &Pv::int(0))? {
            if self.pv_truthy(&x_cut(self)?)? {
                return Ok(Pv::Tuple(vec![self.pv_div(b, &a0)?, zero]));
            }
            return Ok(start());
        }
        let e = match expr {
            Pv::E(e) if crate::build::logic::is_expr(e) => e.clone(),
            _ => return Ok(start()),
        };
        let add_to = |pg: &mut Vec<(Expr, Pv)>, k: &Expr, v: Pv| -> Result<()> {
            if let Some(slot) = pg.iter_mut().find(|(g, _)| g == k) {
                slot.1 = self.pv_add(&slot.1, &v)?;
            }
            Ok(())
        };
        let in_gens = |t: &Expr| gens.contains(t);
        // The exponents of the generators in the factors of a term.
        let scan = |pg: &mut Vec<(Expr, Pv)>, factors: Vec<Expr>| -> Result<()> {
            for u in factors {
                let uargs = sympy_args(&u);
                if uargs.is_empty() && in_gens(&u) {
                    add_to(pg, &u, Pv::int(1))?;
                } else if uargs.len() == 2 && in_gens(&uargs[0]) {
                    add_to(pg, &uargs[0], Pv::E(uargs[1].clone()))?;
                }
            }
            Ok(())
        };
        match e.node() {
            Node::Add(_) => {
                for monomial in sympy_args(&e) {
                    if let Node::Pow([base, exp]) = monomial.node() {
                        if in_gens(base) {
                            add_to(&mut power_gens, base, Pv::E(exp.clone()))?;
                        }
                    } else {
                        scan(&mut power_gens, sympy_args(&monomial))?;
                    }
                }
            }
            Node::Mul(_) => scan(&mut power_gens, sympy_args(&e))?,
            Node::Pow([base, exp]) => match power_gens.iter_mut().find(|(g, _)| g == base) {
                Some(slot) => slot.1 = Pv::E(exp.clone()),
                None => power_gens.push((base.clone(), Pv::E(exp.clone()))),
            },
            Node::Symbol(_) => {
                if !in_gens(&e) {
                    return Err(Error::KeyExpr(e.clone()));
                }
                add_to(&mut power_gens, &e, Pv::int(1))?;
            }
            _ => {}
        }
        power_gens.sort_by_key(|(k, _)| crate::display::to_str(k));
        let x_first = || -> Result<Pv> { Ok(Pv::Tuple(vec![self.pv_div(b, &a0)?, zero.clone()])) };
        let y_first =
            || -> Result<Pv> { Ok(Pv::Tuple(vec![zero.clone(), self.pv_div(b, &a1()?)?])) };
        let x0 = if self.pv_cmp(Cmp::Ge, &power_gens[0].1, &power_gens[1].1)? {
            if self.pv_truthy(&y_cut(self)?)? {
                y_first()?
            } else if self.pv_truthy(&x_cut(self)?)? {
                x_first()?
            } else {
                start()
            }
        } else if self.pv_truthy(&x_cut(self)?)? {
            x_first()?
        } else if self.pv_truthy(&y_cut(self)?)? {
            y_first()?
        } else {
            start()
        };
        Ok(x0)
    }
    fn ip_point_sort(&self, poly: &Pv, normal: &Pv, clockwise: &Pv) -> Result<Pv> {
        let pts = if is_polygon(poly) {
            self.ip_vertices(poly)?
        } else {
            self.pv_items(poly)?
        };
        let n = pts.len();
        if n < 2 {
            return Ok(Pv::List(pts));
        }
        let order = Pv::E(if self.pv_truthy(clockwise)? {
            self.one()
        } else {
            self.int(-1)
        });
        let neg_order = self.pv_mul(&order, &Pv::int(-1))?;
        let dim = self.pv_len(&pts[0])?;
        let np = Pv::int(n as i64);
        let axes = if dim == 2 { 2 } else { 3 };
        let mut center_args = vec![];
        for axis in 0..axes {
            let mut s = Pv::int(0);
            for v in &pts {
                s = self.pv_add(&s, &self.ip_coord(v, axis)?)?;
            }
            center_args.push(self.pv_garg(&self.pv_div(&s, &np)?));
        }
        let center = Pv::E(self.geom_new("Point", &center_args, &[])?);
        let c = |axis| self.ip_coord(&center, axis);
        let (s, m, ge, lt, gt) = (
            |a: &Pv, b: &Pv| self.pv_sub(a, b),
            |a: &Pv, b: &Pv| self.pv_mul(a, b),
            |a: &Pv, b: &Pv| self.pv_cmp(Cmp::Ge, a, b),
            |a: &Pv, b: &Pv| self.pv_cmp(Cmp::Lt, a, b),
            |a: &Pv, b: &Pv| self.pv_cmp(Cmp::Gt, a, b),
        );
        let zero = Pv::int(0);
        let compare = |a: &Pv, b: &Pv| -> Result<Option<Pv>> {
            let (ax, ay) = (self.ip_coord(a, 0)?, self.ip_coord(a, 1)?);
            let (bx, by) = (self.ip_coord(b, 0)?, self.ip_coord(b, 1)?);
            let (cx, cy) = (c(0)?, c(1)?);
            let dax = s(&ax, &cx)?;
            let dbx = s(&bx, &cx)?;
            if ge(&dax, &zero)? && lt(&dbx, &zero)? {
                return Ok(Some(neg_order.clone()));
            } else if lt(&dax, &zero)? && ge(&dbx, &zero)? {
                return Ok(Some(order.clone()));
            } else if self.pv_eq(&dax, &zero)? && self.pv_eq(&dbx, &zero)? {
                if ge(&s(&ay, &cy)?, &zero)? || ge(&s(&by, &cy)?, &zero)? {
                    return Ok(Some(if gt(&ay, &by)? {
                        neg_order.clone()
                    } else {
                        order.clone()
                    }));
                }
                return Ok(Some(if gt(&by, &ay)? {
                    neg_order.clone()
                } else {
                    order.clone()
                }));
            }
            let (day, dby) = (s(&ay, &cy)?, s(&by, &cy)?);
            let det = s(&m(&dax, &dby)?, &m(&dbx, &day)?)?;
            if lt(&det, &zero)? {
                return Ok(Some(neg_order.clone()));
            } else if gt(&det, &zero)? {
                return Ok(Some(order.clone()));
            }
            let first = self.pv_add(&m(&dax, &dax)?, &m(&day, &day)?)?;
            let second = self.pv_add(&m(&dbx, &dbx)?, &m(&dby, &dby)?)?;
            Ok(Some(if gt(&first, &second)? {
                neg_order.clone()
            } else {
                order.clone()
            }))
        };
        let compare3d = |a: &Pv, b: &Pv| -> Result<Option<Pv>> {
            let det = self.ip_cross_product(&center, a, b)?;
            let mut dot = Pv::int(0);
            for i in 0..3 {
                let t = m(&self.pv_index(&det, i)?, &self.pv_index(normal, i)?)?;
                dot = self.pv_add(&dot, &t)?;
            }
            if lt(&dot, &zero)? {
                Ok(Some(neg_order.clone()))
            } else if gt(&dot, &zero)? {
                Ok(Some(order.clone()))
            } else {
                Ok(None)
            }
        };
        // `sorted(pts, key=cmp_to_key(...))`: `K(a) < K(b)` is
        // `cmp(a, b) < 0`; the first error ends the sort.
        let error: RefCell<Option<Error>> = RefCell::new(None);
        let mut v = pts;
        crate::order::py_sort::py_sort_by(&mut v, false, |a, b| {
            if error.borrow().is_some() {
                return false;
            }
            let r = if dim == 2 {
                compare(a, b)
            } else {
                compare3d(a, b)
            };
            let r = r.and_then(|o| match o {
                Some(o) => lt(&o, &zero),
                None => Err(Error::Type(
                    "'<' not supported between instances of 'NoneType' and 'int'".into(),
                )),
            });
            match r {
                Ok(b) => b,
                Err(e) => {
                    *error.borrow_mut() = Some(e);
                    false
                }
            }
        });
        if let Some(e) = error.into_inner() {
            return Err(e);
        }
        Ok(Pv::List(v))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntpolyOriginContextInternal {
    /// `x_axis_cut(ls)` (`axis` 1) or `y_axis_cut(ls)` (`axis` 0) of
    /// `best_origin`: where a segment meets the axis, or `()`.
    fn ip_axis_cut(&self, ls: &Pv, axis: usize) -> Result<Pv>;
}

impl IntpolyOriginContextInternal for crate::Context {
    fn ip_axis_cut(&self, ls: &Pv, axis: usize) -> Result<Pv> {
        let pts = self.ip_points(ls)?;
        let (p, q) = (&pts[0], &pts[1]);
        let other = 1 - axis;
        let (pa, qa) = (self.ip_coord(p, axis)?, self.ip_coord(q, axis)?);
        let zero = Pv::E(self.zero());
        if self.pv_is_zero(&pa)? {
            return Ok(Pv::Tuple(self.pv_items(p)?));
        }
        if self.pv_is_zero(&qa)? {
            return Ok(Pv::Tuple(self.pv_items(q)?));
        }
        if self.pv_cmp(Cmp::Lt, &self.pv_div(&pa, &qa)?, &zero)? {
            let (po, qo) = (self.ip_coord(p, other)?, self.ip_coord(q, other)?);
            // `p.y*(p.x - q.x)/(q.y - p.y) + p.x` (and with x, y swapped).
            let t = self.pv_div(
                &self.pv_mul(&pa, &self.pv_sub(&po, &qo)?)?,
                &self.pv_sub(&qa, &pa)?,
            )?;
            let cut = self.pv_add(&t, &po)?;
            return Ok(Pv::Tuple(if axis == 1 {
                vec![cut, zero]
            } else {
                vec![zero, cut]
            }));
        }
        Ok(Pv::Tuple(vec![]))
    }
}
