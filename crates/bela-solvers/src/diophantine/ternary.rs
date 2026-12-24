//! Homogeneous ternary quadratics: `HomogeneousTernaryQuadraticNormal`
//! (`a*x**2 + b*y**2 + c*z**2 = 0` by descent and Holzer reduction),
//! `HomogeneousTernaryQuadratic` (reduced to the normal form),
//! `transformation_to_normal` and the parametrization of a solution.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

use super::classify::{Coeffs, DiopEq, DiopType, as_z, zexpr};
use super::descent::{descent, holzer};
use super::numbers::{Z, ilcm, rational_pq, reconstruct, remove_gcd, sgn, sqf_normal, sqrt_mod};
use super::quadratic::Q;
use super::solutions::SolutionSet;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func};

/// A 3x3 rational matrix, row major.
pub type M3 = [Q; 9];

fn m3mul(a: &M3, b: &M3) -> M3 {
    let mut out: M3 = std::array::from_fn(|_| Q::zero());
    for i in 0..3 {
        for j in 0..3 {
            out[3 * i + j] = (0..3).map(|k| &a[3 * i + k] * &b[3 * k + j]).sum();
        }
    }
    out
}

fn m3_from(v: [i64; 9]) -> M3 {
    v.map(|i| Q::from_integer(Z::from(i)))
}

fn swap_rc(t: &mut M3, i: usize, j: usize) {
    for c in 0..3 {
        t.swap(3 * i + c, 3 * j + c);
    }
    for r in 0..3 {
        t.swap(3 * r + i, 3 * r + j);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineTernaryContext {
    /// `_remove_gcd(*x)` of expressions: integer gcd, else the gcd of the
    /// contents, the quotients by `//` (`floor`).
    fn remove_gcd_exprs(&self, xs: &[Expr]) -> Result<Vec<Expr>>;
    /// `_transformation_to_normal(var, coeff)`.
    fn transformation_to_normal_coeffs(&self, var: &[Expr], coeff: &Coeffs) -> Result<M3>;
    /// `transformation_to_normal(eq)`: `None` unless a homogeneous ternary
    /// quadratic.
    fn transformation_to_normal(&self, eq: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `diop_ternary_quadratic(eq, parameterize)` and
    /// `diop_ternary_quadratic_normal(eq, parameterize)` (`normal_only`):
    /// `None` when `eq` is not of the type.
    fn diop_ternary_quadratic(
        &self,
        eq: &Expr,
        parameterize: bool,
        normal_only: bool,
    ) -> Result<Option<Vec<Option<Expr>>>>;
    /// `parametrize_ternary_quadratic(eq)`.
    fn parametrize_ternary_quadratic(&self, eq: &Expr) -> Result<Option<Vec<Option<Expr>>>>;
    /// `_diop_ternary_quadratic_normal(var, coeff)`.
    fn diop_ternary_normal_sol(&self, var: &[Expr], coeff: &Coeffs) -> Result<SolutionSet>;
}

impl DiophantineTernaryContext for crate::Context {
    fn remove_gcd_exprs(&self, xs: &[Expr]) -> Result<Vec<Expr>> {
        if xs.len() < 2 {
            return Err(Error::Type(
                "_remove_gcd(a,b,c) or _remove_gcd(*container)".into(),
            ));
        }
        let ints: Option<Vec<Z>> = xs.iter().map(as_z).collect();
        let g = match ints {
            Some(v) => super::numbers::igcd(&v),
            None => {
                let fx: Vec<&Expr> = xs.iter().filter(|e| !e.is_zero()).collect();
                if fx.len() < 2 {
                    return Ok(xs.to_vec());
                }
                let mut cs = vec![];
                for i in fx {
                    let (c, _) = self.as_content_primitive(i, true);
                    cs.push(as_z(&c).ok_or_else(|| {
                        Error::InvalidArgument(format!("{c:?} is not an integer"))
                    })?);
                }
                super::numbers::igcd(&cs)
            }
        };
        if g.is_one() {
            return Ok(xs.to_vec());
        }
        if g.is_zero() {
            return Err(Error::ZeroDivision(
                "integer division or modulo by zero".into(),
            ));
        }
        let ge = self.integer(g.clone());
        Ok(xs
            .iter()
            .map(|i| match as_z(i) {
                Some(v) => self.integer(v.div_floor(&g)),
                None => self.func_(Func::Floor, vec![self.div_(i, &ge)]),
            })
            .collect())
    }
    fn transformation_to_normal_coeffs(&self, var: &[Expr], coeff: &Coeffs) -> Result<M3> {
        let (x, y, zs) = (&var[0], &var[1], &var[2]);
        let g = |k: &Expr| coeff.get(k);
        let qd = |a: &Z, b: &Z| -> Result<Q> {
            if b.is_zero() {
                return Err(Error::ZeroDivision("division by zero".into()));
            }
            Ok(Q::new(a.clone(), b.clone()))
        };
        let (x2, y2, z2) = (self.diop_sq(x), self.diop_sq(y), self.diop_sq(zs));
        let (xy, xz, yz) = (self.kmul(x, y), self.kmul(x, zs), self.kmul(y, zs));
        if [&x2, &y2, &z2].iter().all(|k| g(k).is_zero()) {
            let (mut a, mut b, c) = (g(&xy), g(&yz), g(&xz));
            let swap = a.is_zero();
            if swap {
                std::mem::swap(&mut a, &mut b);
            }
            let one = Q::one();
            let mut t: M3 = [
                one.clone(),
                one.clone(),
                qd(&-&b, &a)?,
                one.clone(),
                -one.clone(),
                qd(&-&c, &a)?,
                Q::zero(),
                Q::zero(),
                one,
            ];
            if swap {
                swap_rc(&mut t, 0, 1);
            }
            return Ok(t);
        }
        if g(&x2).is_zero() {
            if g(&y2).is_zero() {
                let mut t = self
                    .transformation_to_normal_coeffs(&[zs.clone(), y.clone(), x.clone()], coeff)?;
                swap_rc(&mut t, 0, 2);
                return Ok(t);
            }
            let mut t =
                self.transformation_to_normal_coeffs(&[y.clone(), x.clone(), zs.clone()], coeff)?;
            swap_rc(&mut t, 0, 1);
            return Ok(t);
        }
        if !g(&xy).is_zero() || !g(&xz).is_zero() {
            let (a, b, c, dd, e, f) = (g(&x2), g(&xy), g(&xz), g(&y2), g(&yz), g(&z2));
            let mut c2 = Coeffs::default();
            c2.set(x2.clone(), &a * &a * 4);
            c2.set(y2.clone(), &a * &dd * 4 - &b * &b);
            c2.set(z2.clone(), &a * &f * 4 - &c * &c);
            c2.set(yz.clone(), &a * &e * 4 - &b * &c * 2);
            c2.set(xy.clone(), Z::zero());
            c2.set(xz.clone(), Z::zero());
            let t0 = self.transformation_to_normal_coeffs(var, &c2)?;
            let one = Q::one();
            let m: M3 = [
                one.clone(),
                qd(&-&b, &(&a * 2))?,
                qd(&-&c, &(&a * 2))?,
                Q::zero(),
                one.clone(),
                Q::zero(),
                Q::zero(),
                Q::zero(),
                one,
            ];
            return Ok(m3mul(&m, &t0));
        }
        if !g(&yz).is_zero() {
            if g(&y2).is_zero() {
                if g(&z2).is_zero() {
                    return Ok(m3_from([1, 0, 0, 0, 1, 1, 0, 1, -1]));
                }
                let mut t = self
                    .transformation_to_normal_coeffs(&[zs.clone(), y.clone(), x.clone()], coeff)?;
                swap_rc(&mut t, 0, 2);
                return Ok(t);
            }
            let mut t =
                self.transformation_to_normal_coeffs(&[y.clone(), x.clone(), zs.clone()], coeff)?;
            swap_rc(&mut t, 0, 1);
            return Ok(t);
        }
        Ok(m3_from([1, 0, 0, 0, 1, 0, 0, 0, 1]))
    }
    fn transformation_to_normal(&self, eq: &Expr) -> Result<Option<Vec<Expr>>> {
        let (t, d) = self.classify_diop(eq)?;
        if !matches!(
            t,
            DiopType::HomogeneousTernaryQuadratic | DiopType::HomogeneousTernaryQuadraticNormal
        ) {
            return Ok(None);
        }
        let m = self.transformation_to_normal_coeffs(&d.free_symbols, &d.coeff)?;
        Ok(Some(m.iter().map(|i| self.qexpr(i)).collect()))
    }
    fn diop_ternary_quadratic(
        &self,
        eq: &Expr,
        parameterize: bool,
        normal_only: bool,
    ) -> Result<Option<Vec<Option<Expr>>>> {
        let (t, d) = self.classify_diop(eq)?;
        let ok = if normal_only {
            t == DiopType::HomogeneousTernaryQuadraticNormal
        } else {
            matches!(
                t,
                DiopType::HomogeneousTernaryQuadratic | DiopType::HomogeneousTernaryQuadraticNormal
            )
        };
        if !ok {
            return Ok(None);
        }
        let sol = if normal_only {
            let eq = self.coeffs_expr(&d.coeff);
            let dn = self.diop_eq(&eq, Some(&d.free_symbols))?;
            let pp = self.diop_pre_solve(&dn, DiopType::HomogeneousTernaryQuadraticNormal, None)?;
            Some(self.diop_solve_ternary_normal(&dn, &pp)?)
        } else {
            self.diop_ternary_quadratic_sol(&d.free_symbols, &d.coeff)?
        };
        let first = match sol {
            Some(s) => s
                .sols
                .first()
                .map(|t| [t[0].clone(), t[1].clone(), t[2].clone()]),
            None => return Err(Error::Type("object of type 'NoneType' has no len()".into())),
        };
        if parameterize {
            return self
                .parametrize_ternary(first, &d.free_symbols, &d.coeff)
                .map(Some);
        }
        Ok(Some(match first {
            Some(s) => s.into_iter().map(Some).collect(),
            None => vec![None, None, None],
        }))
    }
    fn parametrize_ternary_quadratic(&self, eq: &Expr) -> Result<Option<Vec<Option<Expr>>>> {
        let (t, d) = self.classify_diop(eq)?;
        if !matches!(
            t,
            DiopType::HomogeneousTernaryQuadratic | DiopType::HomogeneousTernaryQuadraticNormal
        ) {
            return Ok(None);
        }
        let s = self
            .diop_ternary_quadratic_sol(&d.free_symbols, &d.coeff)?
            .ok_or_else(|| Error::Type("'NoneType' object is not iterable".into()))?;
        let first = s
            .sols
            .first()
            .map(|t| [t[0].clone(), t[1].clone(), t[2].clone()])
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        self.parametrize_ternary(Some(first), &d.free_symbols, &d.coeff)
            .map(Some)
    }
    fn diop_ternary_normal_sol(&self, var: &[Expr], coeff: &Coeffs) -> Result<SolutionSet> {
        let eq = self.coeffs_expr(coeff);
        let d = self.diop_eq(&eq, Some(var))?;
        let pp = self.diop_pre_solve(&d, DiopType::HomogeneousTernaryQuadraticNormal, None)?;
        self.diop_solve_ternary_normal(&d, &pp)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiophantineTernaryContextInternal {
    /// The key `a*b` of a coefficient dict.
    fn kmul(&self, a: &Expr, b: &Expr) -> Expr;
    /// `sum(i*coeff[i] for i in coeff)`.
    fn coeffs_expr(&self, coeff: &Coeffs) -> Expr;
    /// `HomogeneousTernaryQuadraticNormal(eq, free_symbols=var).solve()`.
    fn diop_solve_ternary_normal(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet>;
    /// `_diop_ternary_quadratic(var, coeff)`: `None` when the equation is
    /// neither homogeneous ternary type.
    fn diop_ternary_quadratic_sol(
        &self,
        var: &[Expr],
        coeff: &Coeffs,
    ) -> Result<Option<SolutionSet>>;
    /// `unpack_sol(_diop_ternary_quadratic(var, coeff))`.
    fn ternary_unpack(&self, var: &[Expr], coeff: &Coeffs) -> Result<Option<[Expr; 3]>>;
    /// `HomogeneousTernaryQuadratic(eq, free_symbols=var).solve()`.
    fn diop_solve_ternary(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet>;
    /// `_parametrize_ternary_quadratic(solution, var, coeff)`.
    fn parametrize_ternary(
        &self,
        solution: Option<[Expr; 3]>,
        var: &[Expr],
        coeff: &Coeffs,
    ) -> Result<Vec<Option<Expr>>>;
}

impl DiophantineTernaryContextInternal for crate::Context {
    fn kmul(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn coeffs_expr(&self, coeff: &Coeffs) -> Expr {
        self.add_(
            coeff
                .0
                .iter()
                .map(|(i, c)| self.mul_(vec![i.clone(), zexpr(self, c)]))
                .collect(),
        )
    }
    fn diop_solve_ternary_normal(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet> {
        let var = &d.free_symbols;
        let (x, y, zs) = (&var[0], &var[1], &var[2]);
        let a = d.coeff.get(&self.diop_sq(x));
        let b = d.coeff.get(&self.diop_sq(y));
        let c = d.coeff.get(&self.diop_sq(zs));
        let ([sqa, sqb, sqc], [a1, b1, c1], [a2, b2, c2]) = sqf_normal(&a, &b, &c)?;
        let aa = -&a2 * &c2;
        let bb = -&b2 * &c2;
        let mut result = SolutionSet::new(var, params);
        if aa.is_negative() && bb.is_negative() {
            return Ok(result);
        }
        if sqrt_mod(&(-&b2 * &c2), &a2).is_none()
            || sqrt_mod(&(-&c2 * &a2), &b2).is_none()
            || sqrt_mod(&(-&a2 * &b2), &c2).is_none()
        {
            return Ok(result);
        }
        let (z0, x0, y0) = descent(&aa, &bb)?;
        let (z0, q) = rational_pq(&z0, &c2.abs())?;
        let v = remove_gcd(&[x0 * &q, y0 * &q, z0])?;
        let (mut x0, mut y0, mut z0) = (v[0].clone(), v[1].clone(), v[2].clone());
        if sgn(&a) == sgn(&b) {
            (x0, y0, z0) = holzer(&x0, &y0, &z0, &a2.abs(), &b2.abs(), &c2.abs())?;
        } else if sgn(&a) == sgn(&c) {
            let (xx, zz, yy) = holzer(&x0, &z0, &y0, &a2.abs(), &c2.abs(), &b2.abs())?;
            (x0, y0, z0) = (xx, yy, zz);
        } else {
            let (yy, zz, xx) = holzer(&y0, &z0, &x0, &b2.abs(), &c2.abs(), &a2.abs())?;
            (x0, y0, z0) = (xx, yy, zz);
        }
        let x0 = reconstruct(&b1, &c1, &x0)?;
        let y0 = reconstruct(&a1, &c1, &y0)?;
        let z0 = reconstruct(&a1, &b1, &z0)?;
        let sq_lcm = ilcm(&[sqa.clone(), sqb.clone(), sqc.clone()]);
        let x0 = (x0 * &sq_lcm).div_floor(&sqa).abs();
        let y0 = (y0 * &sq_lcm).div_floor(&sqb).abs();
        let z0 = (z0 * &sq_lcm).div_floor(&sqc).abs();
        let v = remove_gcd(&[x0, y0, z0])?;
        result.add(self, v.into_iter().map(|i| self.integer(i)).collect())?;
        Ok(result)
    }
    fn diop_ternary_quadratic_sol(
        &self,
        var: &[Expr],
        coeff: &Coeffs,
    ) -> Result<Option<SolutionSet>> {
        let eq = self.coeffs_expr(coeff);
        let probe = self.diop_eq(&eq, None)?;
        for t in [
            DiopType::HomogeneousTernaryQuadratic,
            DiopType::HomogeneousTernaryQuadraticNormal,
        ] {
            if self.diop_matches(&probe, t) {
                let d = self.diop_eq(&eq, Some(var))?;
                return self
                    .diop_type_solve(&d, t, None, super::Limit::Default)
                    .map(Some);
            }
        }
        Ok(None)
    }
    fn ternary_unpack(&self, var: &[Expr], coeff: &Coeffs) -> Result<Option<[Expr; 3]>> {
        match self.diop_ternary_quadratic_sol(var, coeff)? {
            None => Err(Error::Type("object of type 'NoneType' has no len()".into())),
            Some(s) => Ok(s
                .sols
                .first()
                .map(|t| [t[0].clone(), t[1].clone(), t[2].clone()])),
        }
    }
    fn diop_solve_ternary(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet> {
        let v0 = &d.free_symbols;
        let (x, y, zs) = (&v0[0], &v0[1], &v0[2]);
        let coeff = &d.coeff;
        let mut result = SolutionSet::new(v0, params);
        let g = |k: &Expr| coeff.get(k);
        let ints = |s: [Expr; 3]| -> Result<[Z; 3]> {
            let f = |e: &Expr| as_z(e).ok_or_else(|| Error::Type("expected integers".into()));
            Ok([f(&s[0])?, f(&s[1])?, f(&s[2])?])
        };
        let (xy, xz, yz) = (self.kmul(x, y), self.kmul(x, zs), self.kmul(y, zs));
        let (x2, y2, z2) = (self.diop_sq(x), self.diop_sq(y), self.diop_sq(zs));
        if [&x2, &y2, &z2].iter().all(|k| g(k).is_zero()) {
            if !g(&xz).is_zero() {
                let eq = self.add_(vec![
                    self.mul_(vec![zexpr(self, &g(&xy)), x.clone()]),
                    self.mul_(vec![zexpr(self, &g(&yz)), zs.clone()]),
                    self.neg_(&xz),
                ]);
                let sols = self.diophantine(&eq, None, None, false)?;
                let key = |r: &Vec<Expr>| {
                    self.add_(vec![
                        self.func_(Func::Abs, vec![r[0].clone()]),
                        self.func_(Func::Abs, vec![r[1].clone()]),
                    ])
                };
                let mut best: Option<(Expr, Vec<Expr>)> = None;
                for s in sols {
                    let k = key(&s);
                    best = match best {
                        None => Some((k, s)),
                        Some((bk, bs)) => match self.is_lt(&k, &bk) {
                            Some(true) => Some((k, s)),
                            Some(false) => Some((bk, bs)),
                            None => {
                                return Err(Error::Type(
                                    "cannot determine truth value of Relational".into(),
                                ));
                            }
                        },
                    };
                }
                let (_, s) = best.ok_or_else(|| {
                    Error::InvalidArgument("min() arg is an empty sequence".into())
                })?;
                let sol =
                    self.remove_gcd_exprs(&[s[0].clone(), zexpr(self, &-g(&xz)), s[1].clone()])?;
                result.add(self, sol)?;
                return Ok(result);
            }
            let var = [y.clone(), x.clone(), zs.clone()];
            if let Some([y0, x0, z0]) = self.ternary_unpack(&var, coeff)? {
                result.add(self, vec![x0, y0, z0])?;
            }
            return Ok(result);
        }
        let sol: Option<[Expr; 3]>;
        if g(&x2).is_zero() {
            if g(&y2).is_zero() {
                let var = [zs.clone(), y.clone(), x.clone()];
                sol = self
                    .ternary_unpack(&var, coeff)?
                    .map(|[z0, y0, x0]| [x0, y0, z0]);
            } else {
                let var = [y.clone(), x.clone(), zs.clone()];
                sol = self
                    .ternary_unpack(&var, coeff)?
                    .map(|[y0, x0, z0]| [x0, y0, z0]);
            }
        } else if !g(&xy).is_zero() || !g(&xz).is_zero() {
            let (a, b, c, dd, e, f) = (g(&x2), g(&xy), g(&xz), g(&y2), g(&yz), g(&z2));
            let mut c2 = Coeffs::default();
            c2.set(x2.clone(), &a * &a * 4);
            c2.set(y2.clone(), &a * &dd * 4 - &b * &b);
            c2.set(z2.clone(), &a * &f * 4 - &c * &c);
            c2.set(yz.clone(), &a * &e * 4 - &b * &c * 2);
            c2.set(xy.clone(), Z::zero());
            c2.set(xz.clone(), Z::zero());
            let Some(s) = self.ternary_unpack(v0, &c2)? else {
                return Ok(result);
            };
            let [x0, y0, z0] = ints(s)?;
            let (p, q) = rational_pq(&(&b * &y0 + &c * &z0), &(&a * 2))?;
            sol = Some([&x0 * &q - p, y0 * &q, z0 * &q].map(|i| self.integer(i)));
        } else if !g(&yz).is_zero() {
            if g(&y2).is_zero() {
                if g(&z2).is_zero() {
                    let (b, a) = rational_pq(&-g(&yz), &g(&x2))?;
                    sol = Some([b.clone(), a, b].map(|i| self.integer(i)));
                } else {
                    let var = [zs.clone(), y.clone(), x.clone()];
                    sol = self
                        .ternary_unpack(&var, coeff)?
                        .map(|[z0, y0, x0]| [x0, y0, z0]);
                }
            } else {
                let var = [y.clone(), x.clone(), zs.clone()];
                sol = self
                    .ternary_unpack(&var, coeff)?
                    .map(|[y0, x0, z0]| [x0, y0, z0]);
            }
        } else {
            let eq = self.coeffs_expr(coeff);
            let dn = self.diop_eq(&eq, Some(v0))?;
            let pp = self.diop_pre_solve(&dn, DiopType::HomogeneousTernaryQuadraticNormal, None)?;
            let s = self.diop_solve_ternary_normal(&dn, &pp)?;
            sol = s
                .sols
                .first()
                .map(|t| [t[0].clone(), t[1].clone(), t[2].clone()]);
        }
        let Some(s) = sol else {
            return Ok(result);
        };
        let v = self.remove_gcd_exprs(&s)?;
        result.add(self, v)?;
        Ok(result)
    }
    fn parametrize_ternary(
        &self,
        solution: Option<[Expr; 3]>,
        var: &[Expr],
        coeff: &Coeffs,
    ) -> Result<Vec<Option<Expr>>> {
        let none = || vec![None, None, None];
        let Some([x0, y0, z0]) = solution else {
            return Ok(none());
        };
        if [&x0, &y0, &z0].iter().all(|e| e.is_zero()) {
            return Ok(none());
        }
        if x0.is_zero() && y0.is_zero() {
            let v = [var[2].clone(), var[1].clone(), var[0].clone()];
            let r = self.parametrize_ternary(Some([z0, y0, x0]), &v, coeff)?;
            return Ok(vec![r[2].clone(), r[1].clone(), r[0].clone()]);
        }
        if x0.is_zero() {
            let v = [var[1].clone(), var[0].clone(), var[2].clone()];
            let r = self.parametrize_ternary(Some([y0, x0, z0]), &v, coeff)?;
            return Ok(vec![r[1].clone(), r[0].clone(), r[2].clone()]);
        }
        let (x, y, zs) = (&var[0], &var[1], &var[2]);
        let r = self.int_symbol("r")?;
        let p = self.int_symbol("p")?;
        let q = self.int_symbol("q")?;
        let eq = self.add_(
            coeff
                .0
                .iter()
                .map(|(k, v)| self.mul_(vec![k.clone(), zexpr(self, v)]))
                .collect(),
        );
        let reps = [
            (x.clone(), self.mul_(vec![r.clone(), x0.clone()])),
            (
                y.clone(),
                self.add_(vec![self.mul_(vec![r.clone(), y0.clone()]), p.clone()]),
            ),
            (
                zs.clone(),
                self.add_(vec![self.mul_(vec![r.clone(), z0.clone()]), q.clone()]),
            ),
        ];
        let eq1 = self.mexpand_(&self.subs_dict(&eq, &reps)?);
        let (aa, bb) = self.indep_add_many(&eq1, std::slice::from_ref(&r));
        let xr = self.mul_(vec![aa.clone(), x0.clone()]);
        let br = self.div_(&bb, &r);
        if br.is_zero() {
            // The conic is a pair of lines through this point.
            return Err(Error::NotImplemented(
                "the solutions of a degenerate ternary quadratic form".into(),
            ));
        }
        let yr = self.sub_(
            &self.mul_(vec![aa.clone(), y0.clone()]),
            &self.mexpand_(&self.mul_(vec![br.clone(), p.clone()])),
        );
        let zr = self.sub_(
            &self.mul_(vec![aa, z0.clone()]),
            &self.mexpand_(&self.mul_(vec![br, q.clone()])),
        );
        Ok(self
            .remove_gcd_exprs(&[xr, yr, zr])?
            .into_iter()
            .map(Some)
            .collect())
    }
}
