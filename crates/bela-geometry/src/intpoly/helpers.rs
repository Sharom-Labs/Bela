//! The helpers of `sympy.integrals.intpoly`: `decompose`, `strip`,
//! `norm`, `intersection`, `is_vertex`, `cross_product`,
//! `gradient_terms` and `hyperplane_parameters`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyGcdContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::pyval::{Cmp, Pv, no_attribute};
use crate as geometry;
use crate::GeomClass;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

/// Whether `v` is a `Polygon` (or a subclass).
pub(super) fn is_polygon(v: &Pv) -> bool {
    v.expr()
        .and_then(geometry::class)
        .is_some_and(GeomClass::is_polygon)
}

/// Whether `e` is a `Symbol` (or a `Dummy`).
fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntpolyHelpersContext {
    /// `decompose(expr, separate)`: the homogeneous parts of a polynomial
    /// by degree (a dict), or with `separate` its terms (a set).
    fn ip_decompose(&self, expr: &Pv, separate: bool) -> Result<Pv>;
    /// `norm(point)`: the Euclidean norm (with SymPy's `z` unsquared for a
    /// 3-D `Point`); `None` for other objects.
    fn ip_norm(&self, point: &Pv) -> Result<Pv>;
    /// `intersection(geom_1, geom_2, intersection_type)` of two segments
    /// (`"segment2D"`, `"segment3D"`) or two hyperplanes (`"plane2D"`):
    /// a tuple, or None.
    fn ip_intersection(&self, geom_1: &Pv, geom_2: &Pv, kind: &Pv) -> Result<Pv>;
    /// `is_vertex(ent)`: a 2- or 3-tuple, or a `Point`.
    fn ip_is_vertex(&self, ent: &Pv) -> bool;
    /// `cross_product(v1, v2, v3)`: `(v2 - v1) X (v3 - v1)`.
    fn ip_cross_product(&self, v1: &Pv, v2: &Pv, v3: &Pv) -> Result<Pv>;
    /// `gradient_terms(binomial_power, no_of_gens)`: the monomials up to a
    /// total degree with their exponents, a list (2-D) or nested lists by
    /// total degree, `x` exponent and `z` exponent (3-D).
    fn ip_gradient_terms(&self, binomial_power: &Pv, no_of_gens: &Pv) -> Result<Pv>;
    /// `hyperplane_parameters(poly, vertices)`: the `(a, b)` of the
    /// hyperplane `a.x = b` of each side of a polygon, or of each face of a
    /// 3-polytope (faces as indices of `vertices`).
    fn ip_hyperplane_parameters(&self, poly: &Pv, vertices: &Pv) -> Result<Pv>;
}

impl IntpolyHelpersContext for crate::Context {
    fn ip_decompose(&self, expr: &Pv, separate: bool) -> Result<Pv> {
        let mut poly_dict = Pv::Dict(vec![]);
        match expr {
            Pv::E(e) if crate::build::logic::is_expr(e) && !crate::assume::is_number(e) => {
                if is_symbol(e) {
                    poly_dict.dict_set(self, Pv::int(1), expr.clone())?;
                } else if matches!(e.node(), Node::Add(_)) {
                    let symbols = self.ip_symbol_atoms(e);
                    let mut degrees = vec![];
                    for monom in sympy_args(e) {
                        degrees.push((self.ip_total_degree_in(&monom, &symbols)?, monom));
                    }
                    if separate {
                        return Pv::set_of(
                            self,
                            degrees.into_iter().map(|(_, m)| Pv::E(m)).collect(),
                        );
                    }
                    for (degree, term) in degrees {
                        let term = Pv::E(term);
                        match poly_dict.dict_get(self, &degree)? {
                            Some(old) if self.pv_truthy(&old)? => {
                                let new = self.pv_add(&old, &term)?;
                                poly_dict.dict_set(self, degree, new)?;
                            }
                            _ => poly_dict.dict_set(self, degree, term)?,
                        }
                    }
                } else if let Node::Pow([_, degree]) = e.node() {
                    poly_dict.dict_set(self, Pv::E(degree.clone()), expr.clone())?;
                } else {
                    let mut degree = Pv::int(0);
                    for term in sympy_args(e) {
                        let targs = sympy_args(&term);
                        if targs.is_empty() && is_symbol(&term) {
                            degree = self.pv_add(&degree, &Pv::int(1))?;
                        } else if targs.len() == 2 {
                            degree = self.pv_add(&degree, &Pv::E(targs[1].clone()))?;
                        }
                    }
                    poly_dict.dict_set(self, degree, expr.clone())?;
                }
            }
            _ => poly_dict.dict_set(self, Pv::int(0), expr.clone())?,
        }
        if separate {
            let Pv::Dict(items) = poly_dict else {
                unreachable!()
            };
            return Pv::set_of(self, items.into_iter().map(|(_, v)| v).collect());
        }
        Ok(poly_dict)
    }
    fn ip_norm(&self, point: &Pv) -> Result<Pv> {
        let half = self.ip_half();
        let squares = |items: Vec<Pv>| -> Result<Pv> {
            let mut s = Pv::int(0);
            for c in items {
                s = self.pv_add(&s, &self.pv_pow(&c, &Pv::int(2))?)?;
            }
            Ok(s)
        };
        match point {
            Pv::Tuple(items) | Pv::List(items) => self.pv_pow(&squares(items.clone())?, &half),
            Pv::E(e) if geometry::is_point(e) => {
                let x2 = self.pv_pow(&self.ip_coord(point, 0)?, &Pv::int(2))?;
                let y2 = self.pv_pow(&self.ip_coord(point, 1)?, &Pv::int(2))?;
                let s = if geometry::class(e) == Some(GeomClass::Point2D) {
                    self.pv_add(&x2, &y2)?
                } else {
                    let z = self.ip_coord(point, 2)?;
                    self.pv_add(&self.pv_add(&x2, &y2)?, &z)?
                };
                self.pv_pow(&s, &half)
            }
            Pv::Dict(items) => self.pv_pow(
                &squares(items.iter().map(|(_, v)| v.clone()).collect())?,
                &half,
            ),
            _ => Ok(Pv::None),
        }
    }
    fn ip_intersection(&self, geom_1: &Pv, geom_2: &Pv, kind: &Pv) -> Result<Pv> {
        let Pv::Str(kind) = kind else {
            return Err(Error::Type(format!(
                "'{}' object is not subscriptable",
                kind.type_name()
            )));
        };
        let chars: Vec<char> = kind.chars().collect();
        let stem: String = chars[..chars.len().saturating_sub(2)].iter().collect();
        let (s, d, m) = (
            |a: &Pv, b: &Pv| self.pv_sub(a, b),
            |a: &Pv, b: &Pv| self.pv_div(a, b),
            |a: &Pv, b: &Pv| self.pv_mul(a, b),
        );
        if stem == "segment" {
            let n = match kind.as_str() {
                "segment2D" => 2,
                "segment3D" => 3,
                _ => {
                    return Err(Error::UnboundLocal(
                        "cannot access local variable 'x1' where it is not associated with a value"
                            .into(),
                    ));
                }
            };
            let p = self.ip_points(geom_1)?;
            let q = self.ip_points(geom_2)?;
            let c1 = self.pv_unpack(&p[0], n)?;
            let c2 = self.pv_unpack(&p[1], n)?;
            let c3 = self.pv_unpack(&q[0], n)?;
            let c4 = self.pv_unpack(&q[1], n)?;
            let (x1, y1, x2, y2) = (&c1[0], &c1[1], &c2[0], &c2[1]);
            let (x3, y3, x4, y4) = (&c3[0], &c3[1], &c4[0], &c4[1]);
            let denom = s(&m(&s(x1, x2)?, &s(y3, y4)?)?, &m(&s(y1, y2)?, &s(x3, x4)?)?)?;
            if self.pv_truthy(&denom)? {
                let t1 = s(&m(x1, y2)?, &m(y1, x2)?)?;
                let t2 = s(&m(x3, y4)?, &m(x4, y3)?)?;
                let u = s(&m(&t1, &s(x3, x4)?)?, &m(&t2, &s(x1, x2)?)?)?;
                let v = s(&m(&t1, &s(y3, y4)?)?, &m(&t2, &s(y1, y2)?)?)?;
                return Ok(Pv::Tuple(vec![
                    d(&Pv::E(self.pv_sympify(&u)?), &denom)?,
                    d(&Pv::E(self.pv_sympify(&v)?), &denom)?,
                ]));
            }
        }
        if stem == "plane" && kind == "plane2D" {
            let a1 = self.pv_unpack(&self.pv_index(geom_1, 0)?, 2)?;
            let a2 = self.pv_unpack(&self.pv_index(geom_2, 0)?, 2)?;
            let (a1x, a1y, a2x, a2y) = (&a1[0], &a1[1], &a2[0], &a2[1]);
            let b1 = self.pv_index(geom_1, 1)?;
            let b2 = self.pv_index(geom_2, 1)?;
            let denom = s(&m(a1x, a2y)?, &m(a2x, a1y)?)?;
            if self.pv_truthy(&denom)? {
                let u = s(&m(&b1, a2y)?, &m(&b2, a1y)?)?;
                let v = s(&m(&b2, a1x)?, &m(&b1, a2x)?)?;
                return Ok(Pv::Tuple(vec![
                    d(&Pv::E(self.pv_sympify(&u)?), &denom)?,
                    d(&Pv::E(self.pv_sympify(&v)?), &denom)?,
                ]));
            }
        }
        Ok(Pv::None)
    }
    fn ip_is_vertex(&self, ent: &Pv) -> bool {
        match ent {
            Pv::Tuple(v) => matches!(v.len(), 2 | 3),
            Pv::E(e) => geometry::is_point(e),
            _ => false,
        }
    }
    fn ip_cross_product(&self, v1: &Pv, v2: &Pv, v3: &Pv) -> Result<Pv> {
        let mut a = vec![];
        let mut b = vec![];
        for j in 0..3 {
            a.push(self.pv_sub(&self.pv_index(v2, j)?, &self.pv_index(v1, j)?)?);
        }
        for j in 0..3 {
            b.push(self.pv_sub(&self.pv_index(v3, j)?, &self.pv_index(v1, j)?)?);
        }
        let (m, s) = (
            |p: &Pv, q: &Pv| self.pv_mul(p, q),
            |p: &Pv, q: &Pv| self.pv_sub(p, q),
        );
        Ok(Pv::List(vec![
            s(&m(&b[2], &a[1])?, &m(&b[1], &a[2])?)?,
            s(&m(&b[0], &a[2])?, &m(&b[2], &a[0])?)?,
            s(&m(&b[1], &a[0])?, &m(&b[0], &a[1])?)?,
        ]))
    }
    fn ip_gradient_terms(&self, binomial_power: &Pv, no_of_gens: &Pv) -> Result<Pv> {
        let g = self.ip_gens(3);
        let mono = |e: &[i64]| -> Result<Expr> {
            let mut r = self.one();
            for (s, k) in g.iter().zip(e) {
                r = self.mul([r, self.pow(s, &self.int(*k))?])?;
            }
            Ok(r)
        };
        let bp = self.ip_as_index(binomial_power)?;
        if self.pv_eq(no_of_gens, &Pv::int(2))? {
            // `int((bp**2 + 3*bp + 2)/2)` slots, filled in order.
            // Exact numerator, then true division as Python does (a huge
            // negative degree asks for a huge list of `None`s).
            let bp128 = i128::from(bp);
            let size = ((bp128 * bp128 + 3 * bp128 + 2) as f64 / 2.0) as i64;
            if size > MAX_GRADIENT_SLOTS {
                return Err(Error::Memory);
            }
            let mut terms = vec![Pv::None; size.max(0) as usize];
            let mut count = 0usize;
            for x_count in 0..=bp {
                for y_count in 0..=(bp - x_count) {
                    let t = Pv::List(vec![
                        Pv::E(mono(&[x_count, y_count, 0])?),
                        Pv::int(x_count),
                        Pv::int(y_count),
                        Pv::int(0),
                    ]);
                    if count >= terms.len() {
                        return Err(Error::Index("list assignment index out of range".into()));
                    }
                    terms[count] = t;
                    count += 1;
                }
            }
            return Ok(Pv::List(terms));
        }
        // The nested table holds every monomial of degree at most `bp` in
        // three variables; refuse a size the 2-D table would refuse.
        let b = i128::from(bp.max(-1));
        let slots = (b + 1)
            .checked_mul(b + 2)
            .and_then(|v| v.checked_mul(b + 3));
        if slots.is_none_or(|v| v / 6 > i128::from(MAX_GRADIENT_SLOTS)) {
            return Err(Error::Memory);
        }
        let mut out = vec![];
        for z_count in 0..=bp {
            let mut xs = vec![];
            for x_count in 0..=z_count {
                let mut ys = vec![];
                let mut y_count = z_count - x_count;
                while y_count >= 0 {
                    let rest = z_count - y_count - x_count;
                    ys.push(Pv::List(vec![
                        Pv::E(mono(&[x_count, y_count, rest])?),
                        Pv::int(x_count),
                        Pv::int(y_count),
                        Pv::int(rest),
                        Pv::int(z_count),
                        Pv::int(x_count),
                        Pv::int(rest),
                        Pv::int(0),
                    ]));
                    y_count -= 1;
                }
                xs.push(Pv::List(ys));
            }
            out.push(Pv::List(xs));
        }
        Ok(Pv::List(out))
    }
    fn ip_hyperplane_parameters(&self, poly: &Pv, vertices: &Pv) -> Result<Pv> {
        let (s, m, d) = (
            |a: &Pv, b: &Pv| self.pv_sub(a, b),
            |a: &Pv, b: &Pv| self.pv_mul(a, b),
            |a: &Pv, b: &Pv| self.pv_div(a, b),
        );
        if is_polygon(poly) {
            let mut vs = self.ip_vertices(poly)?;
            vs.push(vs[0].clone());
            let mut params = vec![];
            for w in vs.windows(2) {
                let (v1, v2) = (&w[0], &w[1]);
                let i = |v: &Pv, k| self.pv_index(v, k);
                let a1 = s(&i(v1, 1)?, &i(v2, 1)?)?;
                let a2 = s(&i(v2, 0)?, &i(v1, 0)?)?;
                let b = s(&m(&i(v2, 0)?, &i(v1, 1)?)?, &m(&i(v2, 1)?, &i(v1, 0)?)?)?;
                let seq = [&a1, &a2, &b]
                    .iter()
                    .map(|v| self.pv_sympify(v))
                    .collect::<Result<Vec<_>>>()?;
                let factor = Pv::E(self.ip_gcd_list(&seq)?);
                let b = d(&Pv::E(self.pv_sympify(&b)?), &factor)?;
                let a = Pv::Tuple(vec![
                    d(&Pv::E(self.pv_sympify(&a1)?), &factor)?,
                    d(&Pv::E(self.pv_sympify(&a2)?), &factor)?,
                ]);
                params.push(Pv::Tuple(vec![a, b]));
            }
            return Ok(Pv::List(params));
        }
        let mut params = vec![];
        for polygon in self.pv_items(poly)? {
            let first3: Vec<Pv> = self.pv_items(&polygon)?.into_iter().take(3).collect();
            let mut vs = vec![];
            for vertex in &first3 {
                vs.push(self.pv_get(vertices, vertex)?);
            }
            if vs.len() != 3 {
                return Err(Error::Unpack {
                    expected: 3,
                    got: vs.len(),
                });
            }
            let normal = self.ip_cross_product(&vs[0], &vs[1], &vs[2])?;
            let mut b = Pv::int(0);
            for j in 0..3 {
                let t = m(&self.pv_index(&normal, j)?, &self.pv_index(&vs[0], j)?)?;
                b = self.pv_add(&b, &t)?;
            }
            let items = self.pv_items(&normal)?;
            let seq = items
                .iter()
                .map(|v| self.pv_sympify(v))
                .collect::<Result<Vec<_>>>()?;
            let mut fac = Pv::E(self.ip_gcd_list(&seq)?);
            if self.pv_is_zero(&fac)? {
                fac = Pv::int(1);
            }
            let normal = items
                .iter()
                .map(|j| d(j, &fac))
                .collect::<Result<Vec<_>>>()?;
            let b = d(&b, &fac)?;
            params.push(Pv::Tuple(vec![Pv::List(normal), b]));
        }
        Ok(Pv::List(params))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntpolyHelpersContextInternal {
    /// `sympy.abc.x`, `y`, `z`.
    fn ip_gens(&self, n: usize) -> Vec<Expr>;
    /// `S.Half`.
    fn ip_half(&self) -> Pv;
    /// `p.points` of a linear entity.
    fn ip_points(&self, v: &Pv) -> Result<Vec<Pv>>;
    /// `p.x`, `p.y` or `p.z` of a point (`axis` 0, 1, 2).
    fn ip_coord(&self, v: &Pv, axis: usize) -> Result<Pv>;
    /// `poly.vertices` of a polygon.
    fn ip_vertices(&self, v: &Pv) -> Result<Vec<Pv>>;
    /// `expr.atoms(Symbol)`.
    fn ip_symbol_atoms(&self, e: &Expr) -> Vec<Expr>;
    /// `sum(degree_list(monom, *symbols))`.
    fn ip_total_degree_in(&self, monom: &Expr, symbols: &[Expr]) -> Result<Pv>;
    /// The terms `(monomial, coefficient)` of `expr` as a polynomial in the
    /// first `n` coordinates; other symbols are constants. An error for
    /// anything else (`1/x`, `sin(x)`): the reductions below only end for
    /// polynomials.
    fn ip_terms(&self, expr: &Pv, n: usize) -> Result<Vec<(usize, Expr, Expr)>>;
    /// The homogeneous parts of `expr` in the first `n` coordinates, as a
    /// dict from the degree.
    fn ip_homogeneous_parts(&self, expr: &Pv, n: usize) -> Result<Pv>;
    /// `strip(monom)`: the coefficient and the monomial.
    fn ip_strip(&self, monom: &Expr) -> Result<(Expr, Expr)>;
    /// `range(n)` bound of a Python integer (an `int` or an `Integer`).
    fn ip_as_index(&self, v: &Pv) -> Result<i64>;
    /// `gcd_list(seq)` of numbers or polynomials (no generators given).
    fn ip_gcd_list(&self, seq: &[Expr]) -> Result<Expr>;
    /// `a > 0` and friends on values.
    fn ip_gt0(&self, v: &Pv) -> Result<bool>;
}

/// The largest `[None] * size` gradient table built (2 GiB of pointers in
/// CPython); larger requests come from absurd degrees such as a negative
/// machine-word minimum, where the reference raises `MemoryError`.
const MAX_GRADIENT_SLOTS: i64 = 1 << 28;

impl IntpolyHelpersContextInternal for crate::Context {
    fn ip_gens(&self, n: usize) -> Vec<Expr> {
        ["x", "y", "z"][..n]
            .iter()
            .map(|s| self.symbol(s))
            .collect()
    }
    fn ip_half(&self) -> Pv {
        Pv::E(self.ghalf())
    }
    fn ip_points(&self, v: &Pv) -> Result<Vec<Pv>> {
        match v.expr() {
            Some(e) if geometry::class(e).is_some_and(GeomClass::is_linear) => {
                Ok(e.args().iter().cloned().map(Pv::E).collect())
            }
            _ => Err(no_attribute(v, "points")),
        }
    }
    fn ip_coord(&self, v: &Pv, axis: usize) -> Result<Pv> {
        let name = ["x", "y", "z"][axis];
        match v.expr().and_then(geometry::class) {
            Some(GeomClass::Point2D) if axis < 2 => {
                Ok(Pv::E(v.expr().unwrap().args()[axis].clone()))
            }
            Some(GeomClass::Point3D) => Ok(Pv::E(v.expr().unwrap().args()[axis].clone())),
            _ => Err(no_attribute(v, name)),
        }
    }
    fn ip_vertices(&self, v: &Pv) -> Result<Vec<Pv>> {
        let e = v.expr().ok_or_else(|| no_attribute(v, "vertices"))?;
        Ok(self.polygon_vertices(e)?.into_iter().map(Pv::E).collect())
    }
    fn ip_symbol_atoms(&self, e: &Expr) -> Vec<Expr> {
        let mut out: Vec<Expr> = vec![];
        for n in crate::traverse::post_order(std::slice::from_ref(e)) {
            if is_symbol(&n) && !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }
    fn ip_total_degree_in(&self, monom: &Expr, symbols: &[Expr]) -> Result<Pv> {
        let p = self.poly_new(monom, symbols, None)?;
        let mut s = Pv::int(0);
        for i in 0..p.gens.len() {
            let d = match self.poly_degree(&p, i) {
                Some(d) => self.int(d),
                None => self.special(crate::expr::Special::NegativeInfinity),
            };
            s = self.pv_add(&s, &Pv::E(d))?;
        }
        Ok(s)
    }
    fn ip_terms(&self, expr: &Pv, n: usize) -> Result<Vec<(usize, Expr, Expr)>> {
        let e = self.pv_sympify(expr)?;
        let gens = self.ip_gens(n);
        let p = self.poly_new(&e, &gens, None)?;
        let mut out = vec![];
        for (exponents, coeff) in self.poly_terms(&p) {
            if coeff.is_zero() {
                continue;
            }
            let mut factors = vec![];
            for (g, &k) in gens.iter().zip(&exponents) {
                factors.push(self.pow(g, &self.integer(k as i64))?);
            }
            out.push((exponents.iter().sum(), self.mul(factors)?, coeff));
        }
        Ok(out)
    }
    fn ip_homogeneous_parts(&self, expr: &Pv, n: usize) -> Result<Pv> {
        let mut parts = Pv::Dict(vec![]);
        for (degree, monom, coeff) in self.ip_terms(expr, n)? {
            let degree = Pv::int(degree as i64);
            let mut part = Pv::E(self.mul([coeff, monom])?);
            if let Some(old) = parts.dict_get(self, &degree)? {
                part = self.pv_add(&old, &part)?;
            }
            parts.dict_set(self, degree, part)?;
        }
        Ok(parts)
    }
    fn ip_strip(&self, monom: &Expr) -> Result<(Expr, Expr)> {
        if crate::assume::facts(monom).zero() == Some(true) {
            return Ok((self.zero(), self.zero()));
        }
        if crate::assume::is_number(monom) {
            return Ok((monom.clone(), self.one()));
        }
        // `LC(monom)`.
        let p = self.poly_new(monom, &[], None)?;
        let coeff = self.poly_lc(&p);
        let m = self.div(monom, &coeff)?;
        Ok((coeff, m))
    }
    fn ip_as_index(&self, v: &Pv) -> Result<i64> {
        let i = match v {
            Pv::Int(i) => Some(i.clone()),
            Pv::Bool(b) => Some(Integer::Small(i64::from(*b))),
            Pv::E(e) => match e.as_number() {
                Some(Number::Integer(i)) => Some(i.clone()),
                _ => None,
            },
            _ => None,
        };
        i.and_then(|i| i.to_i64()).ok_or_else(|| {
            Error::Type(format!(
                "'{}' object cannot be interpreted as an integer",
                v.type_name()
            ))
        })
    }
    fn ip_gcd_list(&self, seq: &[Expr]) -> Result<Expr> {
        if let Some(r) = self.numeric_gcd_list(seq, true)? {
            return Ok(r);
        }
        let opts = bela_polytools::options::PolyOpts::with_gens(&[]);
        let first = vec![false; seq.len()];
        match self.parallel_poly_from_expr_mixed(seq, &first, &opts)? {
            Ok(polys) => {
                if let Some(r) = self.algebraic_gcd_list_shortcut(seq, true)? {
                    return Ok(r);
                }
                let Some((first, rest)) = polys.split_first() else {
                    return Ok(self.zero());
                };
                let mut result = first.clone();
                for p in rest {
                    result = self.poly_gcd2(&result, p)?;
                    if self.poly_as_expr(&result).is_one() {
                        break;
                    }
                }
                Ok(self.poly_as_expr(&result))
            }
            Err(exprs) => match self.numeric_gcd_list(&exprs, true)? {
                Some(r) => Ok(r),
                None => Err(Error::Polynomial(format!(
                    "gcd_list({}) failed without generators",
                    exprs
                        .iter()
                        .map(crate::display::to_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                ))),
            },
        }
    }
    fn ip_gt0(&self, v: &Pv) -> Result<bool> {
        self.pv_cmp(Cmp::Gt, v, &Pv::int(0))
    }
}
