//! The functions of `sympy/geometry/util.py`: `intersection`,
//! `convex_hull`, `closest_points`, `farthest_points`, `centroid`,
//! `are_coplanar`, `are_similar` and `idiff`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_simplify::prelude::FactorContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::{GArg, GVal, GeomClass, class, is_geom, is_point, not_implemented, value_error};
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::function::FunctionHead;

use GeomClass as G;

/// A distance: a Python float (`math.hypot`) or an expression.
#[derive(Clone)]
pub(crate) enum Dist {
    F(f64),
    E(Expr),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UtilContext {
    /// `_ordered_points(p)`.
    fn ordered_points(&self, p: &[Expr]) -> Result<Vec<Expr>>;
    /// `closest_points(*args)`.
    fn closest_points(&self, args: &[GArg]) -> Result<Vec<(Expr, Expr)>>;
    /// `convex_hull(*args, polygon=polygon)`.
    fn convex_hull(&self, args: &[GArg], polygon: bool) -> Result<GVal>;
    /// `farthest_points(*args)`.
    fn farthest_points(&self, args: &[GArg]) -> Result<Vec<(Expr, Expr)>>;
    /// `centroid(*args)`.
    fn geom_centroid(&self, args: &[Expr]) -> Result<Option<Expr>>;
    /// `are_coplanar(*e)`.
    fn geom_are_coplanar(&self, e: &[Expr]) -> Result<bool>;
    /// `are_similar(e1, e2)`.
    fn geom_are_similar(&self, e1: &Expr, e2: &Expr) -> Result<bool>;
    /// `e.is_similar(other)`.
    fn entity_is_similar(&self, e: &Expr, other: &GArg) -> Result<bool>;
    /// `idiff(eq, y, x, n)`; `y` a symbol, a function application or a
    /// sequence of them (`y` first).
    fn idiff(&self, eq: &Expr, y: &GArg, x: &Expr, n: usize) -> Result<Expr>;
    /// `intersection(*entities, pairwise=pairwise)`.
    fn geom_intersection(&self, entities: &[GArg], pairwise: bool) -> Result<Vec<Expr>>;
    /// `e1 == e2` for entities (polygons compare canonically).
    fn entity_eq(&self, a: &Expr, b: &Expr) -> Result<bool>;
}

impl UtilContext for crate::Context {
    fn ordered_points(&self, p: &[Expr]) -> Result<Vec<Expr>> {
        let mut v = p.to_vec();
        self.sort_points(&mut v)?;
        Ok(v)
    }
    fn closest_points(&self, args: &[GArg]) -> Result<Vec<(Expr, Expr)>> {
        let mut p = self.point2d_set(args)?;
        if p.len() < 2 {
            return Err(value_error("At least 2 distinct points must be given."));
        }
        self.sort_points(&mut p)?;
        let rational = Self::all_rational(&p);
        let dx = |i: usize, j: usize| self.sub(&p[i].args()[0], &p[j].args()[0]);
        let dy = |i: usize, j: usize| self.sub(&p[i].args()[1], &p[j].args()[1]);
        let mut rv = vec![(0usize, 1usize)];
        let mut best = self.ghypot(rational, &dx(1, 0)?, &dy(1, 0)?)?;
        let mut left = 0;
        let mut boxq: std::collections::VecDeque<usize> = [0, 1].into_iter().collect();
        for i in 2..p.len() {
            while left < i {
                let d = Dist::E(dx(i, left)?);
                if !self.dist_gt(&d, &best)? {
                    break;
                }
                boxq.pop_front();
                left += 1;
            }
            for &j in boxq.iter() {
                let d = self.ghypot(rational, &dx(i, j)?, &dy(i, j)?)?;
                if self.dist_lt(&d, &best)? {
                    rv = vec![(j, i)];
                } else if self.dist_eq(&d, &best) {
                    rv.push((j, i));
                } else {
                    continue;
                }
                best = d;
            }
            boxq.push_back(i);
        }
        Ok(super::point::uniq_pairs(
            rv.into_iter()
                .map(|(a, b)| (p[a].clone(), p[b].clone()))
                .collect(),
        ))
    }
    fn convex_hull(&self, args: &[GArg], polygon: bool) -> Result<GVal> {
        let mut p: Vec<Expr> = vec![];
        let mut add = |e: &Expr| {
            if !p.contains(e) {
                p.push(e.clone());
            }
        };
        for a in args {
            let e = match a {
                GArg::Expr(e) if is_geom(e) => e.clone(),
                _ => match self.to_point(a, None) {
                    Err(Error::NotImplemented(_)) => {
                        return Err(value_error(format!(
                            "{} is not a GeometryEntity and cannot be made into Point",
                            super::point::arg_str(a)
                        )));
                    }
                    r => r?,
                },
            };
            match class(&e) {
                Some(g) if g.is_point() => add(&e),
                Some(g) if g.is_segment() => {
                    add(&e.args()[0]);
                    add(&e.args()[1]);
                }
                Some(g) if g.is_polygon() => {
                    for v in self.polygon_vertices(&e)? {
                        add(&v);
                    }
                }
                _ => {
                    return Err(not_implemented(format!(
                        "Convex hull for <class '{}'> not implemented.",
                        crate::order::class_name(&e)
                    )));
                }
            }
        }
        if p.iter().any(|x| x.args().len() != 2) {
            return Err(value_error(
                "Can only compute the convex hull in two dimensions",
            ));
        }
        let seg_or = |s: Expr| {
            if polygon {
                GVal::Expr(s)
            } else {
                GVal::Tuple(vec![GVal::Expr(s), GVal::None])
            }
        };
        if p.len() == 1 {
            return Ok(seg_or(p[0].clone()));
        }
        if p.len() == 2 {
            return Ok(seg_or(self.segment(&p[0], &p[1])?));
        }
        let (u, l) = self.hull_chains(&mut p)?;
        let mut ur = u.clone();
        ur.reverse();
        let mut hull = l.clone();
        if ur.len() > 2 {
            hull.extend(ur[1..ur.len() - 1].iter().cloned());
        }
        if hull.len() == 2 {
            return Ok(seg_or(self.segment(&hull[0], &hull[1])?));
        }
        if polygon {
            return Ok(GVal::Expr(self.polygon(&hull)?));
        }
        Ok(GVal::Tuple(vec![GVal::list(u), GVal::list(l)]))
    }
    fn farthest_points(&self, args: &[GArg]) -> Result<Vec<(Expr, Expr)>> {
        let p = self.point2d_set(args)?;
        let rational = Self::all_rational(&p);
        let hull = self.convex_hull(args, false)?;
        let mut pairs: Vec<(Expr, Expr)> = vec![];
        match hull {
            GVal::Tuple(v) if matches!(v[1], GVal::None) => {
                let GVal::Expr(u) = &v[0] else { unreachable!() };
                if is_point(u) {
                    return Err(value_error("At least two distinct points must be given."));
                }
                pairs.push((u.args()[0].clone(), u.args()[1].clone()));
            }
            GVal::Tuple(v) => {
                let as_list = |g: &GVal| -> Vec<Expr> {
                    match g {
                        GVal::List(l) => l
                            .iter()
                            .map(|x| match x {
                                GVal::Expr(e) => e.clone(),
                                _ => unreachable!(),
                            })
                            .collect(),
                        _ => unreachable!(),
                    }
                };
                let (u, l) = (as_list(&v[0]), as_list(&v[1]));
                let mut i = 0;
                let mut j = l.len() - 1;
                while i < u.len() - 1 || j > 0 {
                    pairs.push((u[i].clone(), l[j].clone()));
                    if i == u.len() - 1 {
                        j -= 1;
                    } else if j == 0 {
                        i += 1;
                    } else {
                        let lhs = self.mul([
                            self.sub(&u[i + 1].args()[1], &u[i].args()[1])?,
                            self.sub(&l[j].args()[0], &l[j - 1].args()[0])?,
                        ])?;
                        let rhs = self.mul([
                            self.sub(&l[j].args()[1], &l[j - 1].args()[1])?,
                            self.sub(&u[i + 1].args()[0], &u[i].args()[0])?,
                        ])?;
                        if self.g_is_gt(&lhs, &rhs)? {
                            i += 1;
                        } else {
                            j -= 1;
                        }
                    }
                }
            }
            _ => unreachable!("convex_hull(polygon=False) is a tuple"),
        }
        let mut rv: Vec<(Expr, Expr)> = vec![];
        let mut diam = Dist::F(0.0);
        for (a, b) in pairs {
            let o = self.ordered_points(&[a, b])?;
            let (h, q) = (o[0].clone(), o[1].clone());
            let d = self.ghypot(
                rational,
                &self.sub(&h.args()[0], &q.args()[0])?,
                &self.sub(&h.args()[1], &q.args()[1])?,
            )?;
            if self.dist_gt(&d, &diam)? {
                rv = vec![(h, q)];
            } else if self.dist_eq(&d, &diam) {
                rv.push((h, q));
            } else {
                continue;
            }
            diam = d;
        }
        Ok(super::point::uniq_pairs(rv))
    }
    fn geom_centroid(&self, args: &[Expr]) -> Result<Option<Expr>> {
        if args.is_empty() {
            return Ok(None);
        }
        let mut c = self.pt_ints(&[0, 0])?;
        let den = if args.iter().all(is_point) {
            for g in args {
                c = self.padd(&c, g)?;
            }
            self.integer(args.len() as i64)
        } else if args
            .iter()
            .all(|g| class(g).is_some_and(GeomClass::is_segment))
        {
            let mut total = self.zero();
            for g in args {
                let l = self.linear_length(g)?;
                c = self.padd(&c, &self.point_mul(&self.segment_midpoint(g)?, &l)?)?;
                total = self.add([total, l])?;
            }
            total
        } else if args
            .iter()
            .all(|g| class(g).is_some_and(GeomClass::is_polygon))
        {
            let mut total = self.zero();
            for g in args {
                let a = self.polygon_area(g)?;
                c = self.padd(&c, &self.point_mul(&self.polygon_centroid(g)?, &a)?)?;
                total = self.add([total, a])?;
            }
            total
        } else {
            // No common measure is specified for mixed dimensions/types.
            return Ok(None);
        };
        c = self.point_div(&c, &den)?;
        let v = c
            .args()
            .iter()
            .map(|i| self.gsimp(i))
            .collect::<Result<Vec<_>>>()?;
        self.geom_rebuild(class(&c).expect("point"), v).map(Some)
    }
    fn geom_are_coplanar(&self, e: &[Expr]) -> Result<bool> {
        let mut e = super::point::uniq(e.to_vec());
        if let Some(pos) = e.iter().position(|i| class(i) == Some(G::Plane)) {
            let plane = e.remove(pos);
            for p in &e {
                if self.entity_is_coplanar(p, &plane)? != Some(true) {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if e.iter().all(|i| class(i) == Some(G::Point3D)) {
            if e.len() < 3 {
                return Ok(false);
            }
            let a = e.pop().expect("nonempty");
            let b = e.pop().expect("nonempty");
            let mut rest = vec![];
            for i in e {
                if !self.collinear(&[a.clone(), b.clone(), i.clone()])? {
                    rest.push(i);
                }
            }
            let Some(c) = rest.pop() else {
                return Ok(false);
            };
            let p = self.plane_new(&GArg::Expr(a), &GArg::Expr(b), &GArg::Expr(c), &[])?;
            for i in rest {
                if !self.plane_contains(&p, &GArg::Expr(i))? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        let mut pt3d = vec![];
        for i in &e {
            match class(i) {
                Some(G::Point3D) => pt3d.push(i.clone()),
                Some(g) if g.is_a("LinearEntity3D") => pt3d.extend(i.args().iter().cloned()),
                Some(_) => {
                    for p in i.args() {
                        if is_point(p) {
                            let mut v = p.args().to_vec();
                            v.push(self.zero());
                            pt3d.push(self.pt3(v)?);
                        }
                    }
                }
                None => {}
            }
        }
        self.geom_are_coplanar(&pt3d)
    }
    fn geom_are_similar(&self, e1: &Expr, e2: &Expr) -> Result<bool> {
        if self.entity_eq(e1, e2)? {
            return Ok(true);
        }
        self.entity_is_similar(e1, &GArg::Expr(e2.clone()))
    }
    fn entity_is_similar(&self, e: &Expr, other: &GArg) -> Result<bool> {
        match class(e) {
            Some(g) if g.is_linear() => self.linear_is_similar(e, other),
            Some(G::Triangle) => match other {
                GArg::Expr(o) => self.triangle_is_similar(e, o),
                _ => Ok(false),
            },
            _ => Err(not_implemented("")),
        }
    }
    fn idiff(&self, eq: &Expr, y: &GArg, x: &Expr, n: usize) -> Result<Expr> {
        let (y, dep): (Expr, Option<Vec<Expr>>) = match y {
            GArg::Seq(v) | GArg::List(v) => {
                let v = v
                    .iter()
                    .map(|a| self.sympify_arg(a))
                    .collect::<Result<Vec<_>>>()?;
                (v[0].clone(), Some(v))
            }
            GArg::Expr(e)
                if matches!(e.node(), Node::Compound(crate::expr::Compound::Tuple, _)) =>
            {
                (e.args()[0].clone(), Some(e.args().to_vec()))
            }
            GArg::Expr(e) if matches!(e.node(), Node::Symbol(_)) => {
                (e.clone(), Some(vec![e.clone()]))
            }
            GArg::Expr(e) if matches!(e.node(), Node::Apply(..)) => (e.clone(), None),
            _ => {
                return Err(value_error(format!(
                    "expecting x-dependent symbol(s) or function(s) but got: {}",
                    super::point::arg_str(y)
                )));
            }
        };
        let mut f: Vec<(Expr, Expr)> = vec![];
        let mut free: Vec<Expr> = self.free_symbols(eq).iter().cloned().collect();
        crate::order::ordered(&mut free);
        for s in free {
            if s == *x {
                continue;
            }
            let Some(dep) = &dep else {
                return Err(Error::Unsupported(
                    "cannot access free variable 'dep'".into(),
                ));
            };
            if dep.contains(&s) {
                let name = match s.node() {
                    Node::Symbol(sym) => sym.name().to_string(),
                    _ => continue,
                };
                let head = FunctionHead::undefined(&name, &[])?;
                f.push((s.clone(), self.apply(&head, std::slice::from_ref(x))?));
            }
        }
        let mut dydx = if let Node::Symbol(sym) = y.node() {
            let head = FunctionHead::undefined(sym.name(), &[])?;
            self.diff1(&self.apply(&head, std::slice::from_ref(x))?, x)?
        } else {
            self.diff1(&y, x)?
        };
        let mut eq = self.gsubs_seq(eq, &f)?;
        let mut derivs: Vec<(Expr, Expr)> = vec![];
        let hints = crate::Hints {
            deep: false,
            power_base: false,
            power_exp: false,
            mul: true,
            log: false,
            multinomial: false,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        for i in 0..n {
            let deq = self.diff1(&eq, x)?;
            let b = self.gxreplace(&deq, &[(dydx.clone(), self.zero())])?;
            let a = self.gxreplace(&self.sub(&deq, &b)?, &[(dydx.clone(), self.one())])?;
            let q = self.gsubs_seq(&self.neg(&self.div(&b, &a)?)?, &derivs)?;
            let c = self.cancel(&q, &[])?;
            let m = self.expand_hints(&c, &hints)?;
            let yp = self.factor_terms_pub(&m)?;
            if i == n - 1 {
                let back: Vec<(Expr, Expr)> =
                    f.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
                return self.gsubs_seq(&yp, &back);
            }
            derivs.push((dydx.clone(), yp.clone()));
            eq = self.sub(&dydx, &yp)?;
            dydx = self.diff1(&dydx, x)?;
        }
        Err(value_error("n must be positive"))
    }
    fn geom_intersection(&self, entities: &[GArg], pairwise: bool) -> Result<Vec<Expr>> {
        if entities.len() <= 1 {
            return Ok(vec![]);
        }
        let mut prec: Option<i64> = None;
        let mut ents = vec![];
        for e in entities {
            let e = match e {
                GArg::Expr(x) if is_geom(x) => x.clone(),
                _ => self.to_point(e, None)?,
            };
            let mut reps: Vec<(Expr, Expr)> = vec![];
            for f in crate::traverse::post_order(std::slice::from_ref(&e)) {
                if let Node::Number(crate::Number::Float(fl)) = f.node() {
                    let p = fl.prec();
                    prec = Some(prec.map_or(p, |q: i64| q.min(p)));
                    if !reps.iter().any(|(k, _)| *k == f) {
                        let opts = crate::build::simplification_options::NsimplifyOpts {
                            rational: Some(true),
                            ..Default::default()
                        };
                        reps.push((f.clone(), self.nsimplify(&f, &opts)?));
                    }
                }
            }
            ents.push(if reps.is_empty() {
                e
            } else {
                self.gxreplace(&e, &reps)?
            });
        }
        let res = if !pairwise {
            let mut res = self.entity_intersection(&ents[0], &GArg::Expr(ents[1].clone()))?;
            for entity in &ents[2..] {
                let mut newres = vec![];
                for x in &res {
                    newres.extend(self.entity_intersection(x, &GArg::Expr(entity.clone()))?);
                }
                res = newres;
            }
            res
        } else {
            let mut ans = vec![];
            for j in 0..ents.len() {
                for k in j + 1..ents.len() {
                    ans.extend(self.geom_intersection(
                        &[GArg::Expr(ents[j].clone()), GArg::Expr(ents[k].clone())],
                        false,
                    )?);
                }
            }
            let mut res = super::point::uniq(ans);
            crate::order::ordered(&mut res);
            res
        };
        if let Some(p) = prec {
            let dps = crate::prec_to_dps(p);
            return res.iter().map(|i| self.geom_evalf(i, dps)).collect();
        }
        Ok(res)
    }
    fn entity_eq(&self, a: &Expr, b: &Expr) -> Result<bool> {
        if class(a).is_some_and(GeomClass::is_polygon)
            && class(b).is_some_and(GeomClass::is_polygon)
        {
            return self.polygon_eq(a, b);
        }
        Ok(a == b)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait UtilContextInternal {
    fn dist_expr(&self, d: &Dist) -> Expr;
    fn dist_lt(&self, a: &Dist, b: &Dist) -> Result<bool>;
    fn dist_gt(&self, a: &Dist, b: &Dist) -> Result<bool>;
    fn dist_eq(&self, a: &Dist, b: &Dist) -> bool;
    /// The `hypot` of `closest_points`/`farthest_points`.
    fn ghypot(&self, rational: bool, x: &Expr, y: &Expr) -> Result<Dist>;
    /// Python's comparison of two tuples of expressions (`x.args`).
    fn args_lt(&self, a: &[Expr], b: &[Expr]) -> Result<bool>;
    /// `p.sort(key=lambda x: x.args)`, a `ValueError` when the points
    /// can't be compared.
    fn sort_points(&self, p: &mut [Expr]) -> Result<()>;
    /// `[Point2D(i) for i in set(args)]`.
    fn point2d_set(&self, args: &[GArg]) -> Result<Vec<Expr>>;
    fn all_rational(p: &[Expr]) -> bool;
    /// The upper and lower chains of Andrew's monotone chain algorithm
    /// (`U` in increasing order).
    fn hull_chains(&self, p: &mut [Expr]) -> Result<(Vec<Expr>, Vec<Expr>)>;
    /// `p.is_coplanar(plane)` for the entities `are_coplanar` meets.
    fn entity_is_coplanar(&self, p: &Expr, plane: &Expr) -> Result<Option<bool>>;
    /// `idiff` of expressions.
    fn idiff_expr(&self, eq: &Expr, y: &Expr, x: &Expr, n: usize) -> Result<Expr>;
}

impl UtilContextInternal for crate::Context {
    fn dist_expr(&self, d: &Dist) -> Expr {
        match d {
            Dist::F(f) => self.float(*f),
            Dist::E(e) => e.clone(),
        }
    }
    fn dist_lt(&self, a: &Dist, b: &Dist) -> Result<bool> {
        match (a, b) {
            (Dist::F(x), Dist::F(y)) => Ok(x < y),
            _ => self.g_is_lt(&self.dist_expr(a), &self.dist_expr(b)),
        }
    }
    fn dist_gt(&self, a: &Dist, b: &Dist) -> Result<bool> {
        self.dist_lt(b, a)
    }
    fn dist_eq(&self, a: &Dist, b: &Dist) -> bool {
        match (a, b) {
            (Dist::F(x), Dist::F(y)) => x == y,
            (Dist::E(x), Dist::E(y)) => x == y,
            (Dist::F(f), Dist::E(e)) | (Dist::E(e), Dist::F(f)) => e
                .as_number()
                .is_some_and(|n| matches!(n, crate::Number::Float(_)) && n.to_f64() == *f),
        }
    }
    fn ghypot(&self, rational: bool, x: &Expr, y: &Expr) -> Result<Dist> {
        let f = |e: &Expr| e.as_number().map(crate::Number::to_f64).unwrap_or(f64::NAN);
        if rational {
            return Ok(Dist::F(f(x).hypot(f(y))));
        }
        let arg = self.add([
            self.mul([x.clone(), x.clone()])?,
            self.mul([y.clone(), y.clone()])?,
        ])?;
        if matches!(
            arg.node(),
            Node::Number(crate::Number::Integer(_) | crate::Number::Rational(_))
        ) {
            return Ok(Dist::F(f(&arg).sqrt()));
        }
        Ok(Dist::E(self.sqrt(&arg)?))
    }
    fn args_lt(&self, a: &[Expr], b: &[Expr]) -> Result<bool> {
        for (x, y) in a.iter().zip(b) {
            if x == y {
                continue;
            }
            return self.g_is_lt(x, y);
        }
        Ok(a.len() < b.len())
    }
    fn sort_points(&self, p: &mut [Expr]) -> Result<()> {
        // A stable insertion sort with a fallible comparison.
        for i in 1..p.len() {
            let mut j = i;
            while j > 0 {
                let lt = self
                    .args_lt(p[j].args(), p[j - 1].args())
                    .map_err(|_| value_error("The points could not be sorted."))?;
                if !lt {
                    break;
                }
                p.swap(j, j - 1);
                j -= 1;
            }
        }
        Ok(())
    }
    fn point2d_set(&self, args: &[GArg]) -> Result<Vec<Expr>> {
        let pts = args
            .iter()
            .map(|a| self.to_point(a, Some(2)))
            .collect::<Result<Vec<_>>>()?;
        Ok(super::point::uniq(pts))
    }
    fn all_rational(p: &[Expr]) -> bool {
        p.iter().all(|q| {
            q.args().iter().all(|c| {
                matches!(
                    c.node(),
                    Node::Number(crate::Number::Integer(_) | crate::Number::Rational(_))
                )
            })
        })
    }
    fn hull_chains(&self, p: &mut [Expr]) -> Result<(Vec<Expr>, Vec<Expr>)> {
        self.sort_points(p)?;
        let orientation = |p: &Expr, q: &Expr, r: &Expr| -> Result<Expr> {
            let (px, py) = (&p.args()[0], &p.args()[1]);
            let (qx, qy) = (&q.args()[0], &q.args()[1]);
            let (rx, ry) = (&r.args()[0], &r.args()[1]);
            self.sub(
                &self.mul([self.sub(qy, py)?, self.sub(rx, px)?])?,
                &self.mul([self.sub(qx, px)?, self.sub(ry, py)?])?,
            )
        };
        let mut u: Vec<Expr> = vec![];
        let mut l: Vec<Expr> = vec![];
        for pi in p.iter() {
            while u.len() > 1
                && self.g_is_le(
                    &orientation(&u[u.len() - 2], &u[u.len() - 1], pi)?,
                    &self.zero(),
                )?
            {
                u.pop();
            }
            while l.len() > 1
                && self.g_is_ge(
                    &orientation(&l[l.len() - 2], &l[l.len() - 1], pi)?,
                    &self.zero(),
                )?
            {
                l.pop();
            }
            u.push(pi.clone());
            l.push(pi.clone());
        }
        Ok((u, l))
    }
    fn entity_is_coplanar(&self, p: &Expr, plane: &Expr) -> Result<Option<bool>> {
        if class(p) == Some(G::Plane) {
            return self.plane_is_coplanar(p, plane);
        }
        Err(Error::Attribute(format!(
            "'{}' object has no attribute 'is_coplanar'",
            crate::order::class_name(p)
        )))
    }
    fn idiff_expr(&self, eq: &Expr, y: &Expr, x: &Expr, n: usize) -> Result<Expr> {
        self.idiff(eq, &GArg::Expr(y.clone()), x, n)
    }
}
