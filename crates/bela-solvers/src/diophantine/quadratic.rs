//! Binary quadratic equations `A*x**2 + B*x*y + C*y**2 + D*x + E*y + F =
//! 0`: `BinaryQuadratic.solve` (simple-hyperbolic, parabolic, square and
//! Pell cases), `transformation_to_DN`, `find_DN`, `check_param` and
//! `is_solution_quad`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};
use bela_ntheory::factor::divisors;

use super::classify::{DiopEq, DiopType, as_z, zexpr};
use super::numbers::{Z, divisible, ilcm, rational_pq, remove_gcd, sgn, z};
use super::pell::{DnSol, diop_dn};
use super::solutions::SolutionSet;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::number::Number;

pub(crate) type Q = BigRational;

fn q(v: &Z) -> Q {
    Q::from_integer(v.clone())
}

fn qdiv(a: &Z, b: &Z) -> Result<Q> {
    if b.is_zero() {
        return Err(Error::ZeroDivision("division by zero".into()));
    }
    Ok(Q::new(a.clone(), b.clone()))
}

/// A 2x2 rational matrix (row major) and a 2-vector.
pub type M2 = [Q; 4];
pub type V2 = [Q; 2];

fn m2mul(a: &M2, b: &M2) -> M2 {
    [
        &a[0] * &b[0] + &a[1] * &b[2],
        &a[0] * &b[1] + &a[1] * &b[3],
        &a[2] * &b[0] + &a[3] * &b[2],
        &a[2] * &b[1] + &a[3] * &b[3],
    ]
}

fn m2v(a: &M2, v: &V2) -> V2 {
    [&a[0] * &v[0] + &a[1] * &v[1], &a[2] * &v[0] + &a[3] * &v[1]]
}

/// The six coefficients `a, b, c, d, e, f` of a binary quadratic.
pub(crate) fn quad_coeffs(c: &Context, d: &DiopEq) -> [Z; 6] {
    let (x, y) = (&d.free_symbols[0], &d.free_symbols[1]);
    [
        d.coeff.get(&c.diop_sq(x)),
        d.coeff.get(&c.mul_(vec![x.clone(), y.clone()])),
        d.coeff.get(&c.diop_sq(y)),
        d.coeff.get(x),
        d.coeff.get(y),
        d.coeff.get(&c.one()),
    ]
}

/// `_transformation_to_DN(var, coeff)` on the coefficients.
pub fn transformation_to_dn_coeffs(k: &[Z; 6]) -> Result<(M2, V2)> {
    let v = remove_gcd(k)?;
    let (a, b, c, d, e, f) = (&v[0], &v[1], &v[2], &v[3], &v[4], &v[5]);
    let zero = Q::zero();
    let one = Q::one();
    if !b.is_zero() {
        let (bb, cc) = rational_pq(&(a * 2), b)?;
        let (aa, t) = rational_pq(a, &(&bb * &bb))?;
        let k2 = [
            &aa * &bb,
            z(0),
            &bb * (c * &t - &aa * &cc * &cc),
            d * &t,
            &bb * e * &t - d * &t * &cc,
            f * &t * &bb,
        ];
        let (a0, b0) = transformation_to_dn_coeffs(&k2)?;
        let m = [
            qdiv(&z(1), &bb)?,
            -qdiv(&cc, &bb)?,
            zero.clone(),
            one.clone(),
        ];
        return Ok((m2mul(&m, &a0), m2v(&m, &b0)));
    }
    if !d.is_zero() {
        let (bb, cc) = rational_pq(&(a * 2), d)?;
        let (aa, t) = rational_pq(a, &(&bb * &bb))?;
        let k2 = [
            aa.clone(),
            z(0),
            c * &t,
            z(0),
            e * &t,
            f * &t - &aa * &cc * &cc,
        ];
        let (a0, b0) = transformation_to_dn_coeffs(&k2)?;
        let m = [qdiv(&z(1), &bb)?, zero.clone(), zero.clone(), one.clone()];
        let mb = m2v(&m, &b0);
        return Ok((m2mul(&m, &a0), [&mb[0] - qdiv(&cc, &bb)?, mb[1].clone()]));
    }
    if !e.is_zero() {
        let (bb, cc) = rational_pq(&(c * 2), e)?;
        let (aa, t) = rational_pq(c, &(&bb * &bb))?;
        let k2 = [
            a * &t,
            z(0),
            aa.clone(),
            z(0),
            z(0),
            f * &t - &aa * &cc * &cc,
        ];
        let (a0, b0) = transformation_to_dn_coeffs(&k2)?;
        let m = [one.clone(), zero.clone(), zero.clone(), qdiv(&z(1), &bb)?];
        let mb = m2v(&m, &b0);
        return Ok((m2mul(&m, &a0), [mb[0].clone(), &mb[1] - qdiv(&cc, &bb)?]));
    }
    Ok((
        [qdiv(&z(1), a)?, zero.clone(), zero.clone(), one],
        [zero.clone(), zero],
    ))
}

/// `_find_DN(var, coeff)`: `(D, N)` of the Pell equation `X**2 - D*Y**2 =
/// N` the binary quadratic transforms into.
pub fn find_dn_coeffs(k: &[Z; 6]) -> Result<(Q, Q)> {
    let (m, v) = transformation_to_dn_coeffs(k)?;
    let [a, b, c, d, e, f] = k.clone().map(|i| q(&i));
    // u = m00*X + m01*Y + v0, v = m10*X + m11*Y + v1
    let cx2 = &a * &m[0] * &m[0] + &b * &m[0] * &m[2] + &c * &m[2] * &m[2];
    let cy2 = &a * &m[1] * &m[1] + &b * &m[1] * &m[3] + &c * &m[3] * &m[3];
    let c1 =
        &a * &v[0] * &v[0] + &b * &v[0] * &v[1] + &c * &v[1] * &v[1] + &d * &v[0] + &e * &v[1] + f;
    if cx2.is_zero() {
        return Err(Error::ZeroDivision("division by zero".into()));
    }
    Ok((-cy2 / &cx2, -c1 / cx2))
}

/// The integer value of a rational.
fn q_int(v: &Q) -> Option<Z> {
    v.is_integer().then(|| v.to_integer())
}

/// The distinct integer roots of `a*z**2 + b*z + c` (`a != 0`), ascending
/// (`solveset_real(eq, z).intersect(S.Integers)`).
fn integer_quadratic_roots(a: &Z, b: &Z, c: &Z) -> Vec<Z> {
    let disc: Z = b * b - a * c * 4;
    if disc.is_negative() {
        return vec![];
    }
    let s = disc.sqrt();
    if &s * &s != disc {
        return vec![];
    }
    let mut out = vec![];
    for num in [-b - &s, -b + &s] {
        let den = a * 2;
        if num.mod_floor(&den).is_zero() {
            let r = num.div_floor(&den);
            if !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out.sort();
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineQuadraticContext {
    /// `is_solution_quad(var, coeff, u, v)`.
    fn is_solution_quad(&self, var: &[Expr], d: &DiopEq, u: &Expr, v: &Expr) -> Result<bool>;
    /// `check_param(x, y, a, params)`.
    fn diop_check_param(
        &self,
        x: &Expr,
        y: &Expr,
        a: &Z,
        params: Option<&[Expr]>,
    ) -> Result<SolutionSet>;
    /// `diop_quadratic(eq, param)`: `None` unless `eq` is a binary
    /// quadratic.
    fn diop_quadratic(&self, eq: &Expr, param: Option<&Expr>) -> Result<Option<Vec<Vec<Expr>>>>;
    /// `transformation_to_DN(eq)`: `None` unless binary quadratic.
    fn transformation_to_dn(&self, eq: &Expr) -> Result<Option<(Vec<Expr>, Vec<Expr>)>>;
    /// `find_DN(eq)`: `None` unless binary quadratic.
    fn find_dn(&self, eq: &Expr) -> Result<Option<(Expr, Expr)>>;
}

impl DiophantineQuadraticContext for crate::Context {
    fn is_solution_quad(&self, var: &[Expr], d: &DiopEq, u: &Expr, v: &Expr) -> Result<bool> {
        let rep = [(var[0].clone(), u.clone()), (var[1].clone(), v.clone())];
        let map: crate::hash::ExprMap<Expr> = rep.iter().cloned().collect();
        let terms: Vec<Expr> = d
            .coeff
            .0
            .iter()
            .map(|(i, j)| self.mul_(vec![zexpr(self, j), self.xreplace_one(i, &map)]))
            .collect();
        Ok(self.mexpand_(&self.add_(terms)).is_zero())
    }
    fn diop_check_param(
        &self,
        x: &Expr,
        y: &Expr,
        a: &Z,
        params: Option<&[Expr]>,
    ) -> Result<SolutionSet> {
        let empty = || -> Result<SolutionSet> {
            match params {
                Some(p) => Ok(SolutionSet::new(&[x.clone(), y.clone()], p)),
                None => Err(Error::InvalidArgument(
                    "Parameters must be given as a sequence.".into(),
                )),
            }
        };
        let not_int_number = |e: &Expr| crate::assume::is_number(e) && as_z(e).is_none();
        if not_int_number(x) || not_int_number(y) {
            return empty();
        }
        let m = self.int_symbol("m")?;
        let n = self.int_symbol("n")?;
        let (c, _) = self.as_content_primitive(
            &self.add_(vec![
                self.mul_(vec![m.clone(), x.clone()]),
                self.mul_(vec![n.clone(), y.clone()]),
            ]),
            true,
        );
        let cq = match c.as_number() {
            Some(Number::Integer(_)) => Z::one(),
            Some(Number::Rational(r)) => r.denom().to_big(),
            _ => Z::one(),
        };
        if !a.mod_floor(&cq).is_zero() {
            return empty();
        }
        let eq = self.sub_(
            &self.clear_coefficients(x, &m)?.1,
            &self.clear_coefficients(y, &n)?.1,
        );
        let (_, eq) = self.as_content_primitive(&eq, true);
        match self.diop_solve_any(&eq, params)? {
            Some(s) => Ok(s),
            None => Err(Error::Type("object of type 'NoneType' has no len()".into())),
        }
    }
    fn diop_quadratic(&self, eq: &Expr, param: Option<&Expr>) -> Result<Option<Vec<Vec<Expr>>>> {
        let (t, d) = self.classify_diop(eq)?;
        if t != DiopType::BinaryQuadratic {
            return Ok(None);
        }
        let parameters = match param {
            Some(p) => Some(vec![p.clone(), self.int_symbol("u")?]),
            None => None,
        };
        let r = self.diop_type_solve(&d, t, parameters.as_deref(), super::Limit::Default)?;
        Ok(Some(r.sols))
    }
    fn transformation_to_dn(&self, eq: &Expr) -> Result<Option<(Vec<Expr>, Vec<Expr>)>> {
        let (t, d) = self.classify_diop(eq)?;
        if t != DiopType::BinaryQuadratic {
            return Ok(None);
        }
        let (m, v) = transformation_to_dn_coeffs(&quad_coeffs(self, &d))?;
        Ok(Some((
            m.iter().map(|i| self.qexpr(i)).collect(),
            v.iter().map(|i| self.qexpr(i)).collect(),
        )))
    }
    fn find_dn(&self, eq: &Expr) -> Result<Option<(Expr, Expr)>> {
        let (t, d) = self.classify_diop(eq)?;
        if t != DiopType::BinaryQuadratic {
            return Ok(None);
        }
        let (dd, n) = find_dn_coeffs(&quad_coeffs(self, &d))?;
        Ok(Some((self.qexpr(&dd), self.qexpr(&n))))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiophantineQuadraticContextInternal {
    /// A rational number as an expression.
    fn qexpr(&self, v: &Q) -> Expr;
    /// `P*Matrix([x, y]) + Q` with expression entries.
    fn affine(&self, m: &M2, v: &V2, x: &Expr, y: &Expr) -> [Expr; 2];
    /// `BinaryQuadratic(eq, free_symbols).solve(parameters)`.
    fn diop_solve_binary_quadratic(
        &self,
        d: &DiopEq,
        params: &[Expr],
        given: Option<&[Expr]>,
    ) -> Result<SolutionSet>;
    /// The case of a square discriminant with `A != 0` (Robertson).
    #[allow(clippy::too_many_arguments)]
    fn binary_quadratic_square(
        &self,
        result: &mut SolutionSet,
        var: &[Expr],
        d: &DiopEq,
        _: [&Z; 5],
        discr: &Z,
        t: &Expr,
        given: Option<&[Expr]>,
    ) -> Result<()>;
    /// The Pell case: `B**2 - 4*A*C` not a square.
    fn binary_quadratic_pell(&self, result: &mut SolutionSet, k: &[Z; 6], t: &Expr) -> Result<()>;
    /// `_diop_solve(eq, params)`: the first matching type's solution.
    fn diop_solve_any(&self, eq: &Expr, params: Option<&[Expr]>) -> Result<Option<SolutionSet>>;
}

impl DiophantineQuadraticContextInternal for crate::Context {
    fn qexpr(&self, v: &Q) -> Expr {
        self.rational(v.numer().clone(), v.denom().clone())
            .expect("nonzero denominator")
    }
    fn affine(&self, m: &M2, v: &V2, x: &Expr, y: &Expr) -> [Expr; 2] {
        let row = |a: &Q, b: &Q, c: &Q| {
            self.add_(vec![
                self.add_(vec![
                    self.mul_(vec![self.qexpr(a), x.clone()]),
                    self.mul_(vec![self.qexpr(b), y.clone()]),
                ]),
                self.qexpr(c),
            ])
        };
        [row(&m[0], &m[1], &v[0]), row(&m[2], &m[3], &v[1])]
    }
    fn diop_solve_binary_quadratic(
        &self,
        d: &DiopEq,
        params: &[Expr],
        given: Option<&[Expr]>,
    ) -> Result<SolutionSet> {
        let var = &d.free_symbols;
        let (x, y) = (&var[0], &var[1]);
        let k = quad_coeffs(self, d);
        let v = remove_gcd(&k)?;
        let (a, b, c, dd, e, f) = (&v[0], &v[1], &v[2], &v[3], &v[4], &v[5]);
        let mut result = SolutionSet::new(var, params);
        let (t, u) = (&params[0], &params[1]);
        let discr: Z = b * b - a * c * 4;
        if a.is_zero() && c.is_zero() && !b.is_zero() {
            let k = dd * e - b * f;
            if k.is_zero() {
                let (q, r) = e.div_mod_floor(b);
                if r.is_zero() {
                    result.add(self, vec![zexpr(self, &-q), t.clone()])?;
                }
                let (q, r) = dd.div_mod_floor(b);
                if r.is_zero() {
                    result.add(self, vec![t.clone(), zexpr(self, &-q)])?;
                }
            } else {
                let mut div = divisors(&k, false);
                let neg: Vec<Z> = div.iter().map(|d| -d).collect();
                div.extend(neg);
                for dv in div {
                    let (x0, r) = (&dv - e).div_mod_floor(b);
                    if r.is_zero() {
                        let (q, r) = k.div_mod_floor(&dv);
                        if r.is_zero() {
                            let (y0, r) = (q - dd).div_mod_floor(b);
                            if r.is_zero() {
                                result.add(self, vec![zexpr(self, &x0), zexpr(self, &y0)])?;
                            }
                        }
                    }
                }
            }
        } else if discr.is_zero() {
            if a.is_zero() {
                let swapped = self.diop_eq(&d.equation, Some(&[y.clone(), x.clone()]))?;
                let p2 = [t.clone(), u.clone()];
                let pp = self.diop_pre_solve(&swapped, DiopType::BinaryQuadratic, Some(&p2))?;
                // SymPy recurses here without bound when both swaps keep `A == 0`
                // (`sqrt(2*x) + y`), failing with `RecursionError`.
                let s = crate::recursion::nested(|| {
                    self.diop_solve_binary_quadratic(&swapped, &pp, Some(&p2))
                })??;
                for soln in s.sols {
                    result.add(self, vec![soln[1].clone(), soln[0].clone()])?;
                }
            } else {
                let g = sgn(a) * a.gcd(c);
                let aa = a.div_floor(&g);
                let cc = c.div_floor(&g);
                // sign(B/A)
                let es = sgn(b) * sgn(a);
                let sqa = aa.sqrt();
                let sqc = cc.sqrt();
                let c_ = &es * &sqc * dd - &sqa * e;
                if c_.is_zero() {
                    for root in integer_quadratic_roots(&(&sqa * &g), dd, &(&sqa * f)) {
                        let lin = self.add_(vec![
                            self.mul_(vec![zexpr(self, &sqa), x.clone()]),
                            self.mul_(vec![zexpr(self, &(&es * &sqc)), y.clone()]),
                            zexpr(self, &-root),
                        ]);
                        let t0 = self.int_symbol("t")?;
                        let ans = self.diop_linear(&lin, Some(&t0))?.unwrap_or_default();
                        let pick = |i: usize| -> Result<Expr> {
                            ans.get(i)
                                .cloned()
                                .ok_or_else(|| Error::Index("tuple index out of range".into()))?
                                .ok_or_else(|| Error::Type("Tuple of None".into()))
                        };
                        result.add(self, vec![pick(0)?, pick(1)?])?;
                    }
                } else {
                    let ac = c_.abs();
                    let t2 = self.diop_sq(t);
                    let mut z0 = Z::zero();
                    while z0 < ac {
                        let px = &sqa * &g * &z0 * &z0 + dd * &z0 + &sqa * f;
                        let py = &es * &sqc * &g * &z0 * &z0 + e * &z0 + &es * &sqc * f;
                        if divisible(&px, &c_)? && divisible(&py, &c_)? {
                            let sx = self.add_(vec![
                                self.mul_(vec![zexpr(self, &(-&es * &sqc * &g * &c_)), t2.clone()]),
                                self.mul_(vec![
                                    zexpr(self, &-(e + &es * &sqc * &g * &z0 * Z::from(2))),
                                    t.clone(),
                                ]),
                                zexpr(self, &-py.div_floor(&c_)),
                            ]);
                            let sy = self.add_(vec![
                                self.mul_(vec![zexpr(self, &(&sqa * &g * &c_)), t2.clone()]),
                                self.mul_(vec![
                                    zexpr(self, &(dd + &sqa * &g * &z0 * 2)),
                                    t.clone(),
                                ]),
                                zexpr(self, &px.div_floor(&c_)),
                            ]);
                            result.add(self, vec![sx, sy])?;
                        }
                        z0 += 1;
                    }
                }
            }
        } else if bela_ntheory::primetest::is_square(&discr) {
            if !a.is_zero() {
                self.binary_quadratic_square(
                    &mut result,
                    var,
                    d,
                    [a, b, dd, e, f],
                    &discr,
                    t,
                    given,
                )?;
            } else {
                let swapped = self.diop_eq(&d.equation, Some(&[y.clone(), x.clone()]))?;
                let p2 = [t.clone(), u.clone()];
                let pp = self.diop_pre_solve(&swapped, DiopType::BinaryQuadratic, Some(&p2))?;
                // SymPy recurses here without bound when both swaps keep `A == 0`
                // (`sqrt(2*x) + y`), failing with `RecursionError`.
                let s = crate::recursion::nested(|| {
                    self.diop_solve_binary_quadratic(&swapped, &pp, Some(&p2))
                })??;
                for soln in s.sols.into_iter().rev() {
                    result.add(self, soln.into_iter().rev().collect())?;
                }
            }
        } else {
            self.binary_quadratic_pell(&mut result, &k, t)?;
        }
        Ok(result)
    }
    #[allow(clippy::too_many_arguments)]
    fn binary_quadratic_square(
        &self,
        result: &mut SolutionSet,
        var: &[Expr],
        d: &DiopEq,
        [a, b, dd, e, f]: [&Z; 5],
        discr: &Z,
        t: &Expr,
        given: Option<&[Expr]>,
    ) -> Result<()> {
        let r = discr.sqrt();
        let u = self.int_symbol("u")?;
        let v = self.int_symbol("v")?;
        let ze = |i: Z| zexpr(self, &i);
        let uv = self.mul_(vec![u.clone(), v.clone()]);
        let eq = self.add_(vec![
            self.mul_(vec![ze(a * &r * 4), uv]),
            self.mul_(vec![
                ze(a * dd * 4),
                self.add_(vec![
                    self.mul_(vec![ze(b.clone()), v.clone()]),
                    self.mul_(vec![ze(r.clone()), u.clone()]),
                    self.mul_(vec![ze(r.clone()), v.clone()]),
                    self.mul_(vec![ze(-b), u.clone()]),
                ]),
            ]),
            self.mul_(vec![ze(a * a * e * 8), self.sub_(&u, &v)]),
            ze(a * &r * a * f * 16),
        ]);
        let eq = self.mexpand_(&eq);
        let solution = self.diop_solve(&eq, Some(t))?;
        let sols = match solution {
            super::DiopSolution::Set(s) => s,
            super::DiopSolution::Tuple(_) => {
                return Err(Error::Type("cannot unpack a tuple solution".into()));
            }
        };
        let den_x = ze(a * &r * 4);
        let den_y = ze(&r * 2);
        for s in sols {
            let (s0, t0) = (&s[0], &s[1]);
            let num = self.add_(vec![
                self.mul_(vec![ze(b.clone()), t0.clone()]),
                self.mul_(vec![ze(r.clone()), s0.clone()]),
                self.mul_(vec![ze(r.clone()), t0.clone()]),
                self.mul_(vec![ze(-b), s0.clone()]),
            ]);
            let x0 = self.div_(&num, &den_x);
            let y0 = self.div_(&self.sub_(s0, t0), &den_y);
            let is_sym = |e: &Expr| matches!(e.node(), Node::Symbol(_));
            if is_sym(s0) || is_sym(t0) {
                let ans = self.diop_check_param(&x0, &y0, &(a * &r * 4), given)?;
                for sol in ans.sols {
                    result.add(self, sol)?;
                }
            } else if let (Some(xi), Some(yi)) = (as_z(&x0), as_z(&y0)) {
                if self.is_solution_quad(
                    var,
                    d,
                    &self.integer(xi.clone()),
                    &self.integer(yi.clone()),
                )? {
                    result.add(self, vec![self.integer(xi), self.integer(yi)])?;
                }
            }
        }
        Ok(())
    }
    fn binary_quadratic_pell(&self, result: &mut SolutionSet, k: &[Z; 6], t: &Expr) -> Result<()> {
        let (p, qv) = transformation_to_dn_coeffs(k)?;
        let (dq, nq) = find_dn_coeffs(k)?;
        let (Some(dd), Some(n)) = (q_int(&dq), q_int(&nq)) else {
            return Err(Error::Unsupported("diop_DN of a rational D or N".into()));
        };
        let solns = diop_dn(&dd, &n)?;
        let pairs: Vec<(Z, Z)> = solns
            .iter()
            .filter_map(|s| match s {
                DnSol::Pair(a, b) => Some((a.clone(), b.clone())),
                _ => None,
            })
            .collect();
        if dd.is_negative() {
            for (x0, y0) in &pairs {
                for xs in [-x0, x0.clone()] {
                    for ys in [-y0, y0.clone()] {
                        let s = m2v(&p, &[q(&xs), q(&ys)]);
                        let s = [&s[0] + &qv[0], &s[1] + &qv[1]];
                        if s.iter().all(|i| i.is_integer()) {
                            result.add(
                                self,
                                s.iter().map(|i| self.integer(i.to_integer())).collect(),
                            )?;
                        }
                    }
                }
            }
            return Ok(());
        }
        let mut pell: Vec<(Z, Z)> = vec![];
        for s in pairs.iter().cloned() {
            if !pell.contains(&s) {
                pell.push(s);
            }
        }
        for (x, y) in pell.clone() {
            let s = (-x, -y);
            if !pell.contains(&s) {
                pell.push(s);
            }
        }
        let a1 = diop_dn(&dd, &z(1))?;
        let (tt, uu) = match a1.first() {
            Some(DnSol::Pair(a, b)) => (a.clone(), b.clone()),
            _ => return Err(Error::Index("list index out of range".into())),
        };
        let sqd = self.sqrt(&self.integer(dd.clone()))?;
        let ze = |i: &Z| zexpr(self, i);
        let lin = |c0: &Z, c1: &Z, sign: i64| {
            self.add_(vec![
                ze(c0),
                self.mul_(vec![self.int(sign), ze(c1), sqd.clone()]),
            ])
        };
        let all_int = p.iter().chain(qv.iter()).all(|i| i.is_integer());
        if all_int {
            for (r, s) in &pell {
                let a_ = self.mul_(vec![lin(r, s, 1), self.pow_(&lin(&tt, &uu, 1), t)]);
                let b_ = self.mul_(vec![lin(r, s, -1), self.pow_(&lin(&tt, &uu, -1), t)]);
                let xn = self
                    .mexpand_(&self.div_(&self.add_(vec![a_.clone(), b_.clone()]), &self.int(2)));
                let yn = self.mexpand_(&self.div_(
                    &self.sub_(&a_, &b_),
                    &self.mul_(vec![self.int(2), sqd.clone()]),
                ));
                let s = self.affine(&p, &qv, &xn, &yn);
                result.add(self, s.to_vec())?;
            }
            return Ok(());
        }
        let l = ilcm(
            &p.iter()
                .chain(qv.iter())
                .map(|i| i.denom().clone())
                .collect::<Vec<_>>(),
        );
        let mut kk = 1usize;
        let (mut tk, mut uk) = (tt.clone(), uu.clone());
        while !(&tk - Z::one()).mod_floor(&l).is_zero() || !uk.mod_floor(&l).is_zero() {
            let ntk = &tk * &tt + &dd * &uk * &uu;
            let nuk = &tk * &uu + &uk * &tt;
            tk = ntk;
            uk = nuk;
            kk += 1;
        }
        for (x0, y0) in &pell {
            let (mut xx, mut yy) = (x0.clone(), y0.clone());
            for _ in 0..kk {
                let s = m2v(&p, &[q(&xx), q(&yy)]);
                if [&s[0] + &qv[0], &s[1] + &qv[1]]
                    .iter()
                    .all(|i| i.is_integer())
                {
                    let a_ = self.mul_(vec![
                        self.add_(vec![ze(&xx), self.mul_(vec![sqd.clone(), ze(&yy)])]),
                        self.pow_(
                            &self.add_(vec![ze(&tk), self.mul_(vec![sqd.clone(), ze(&uk)])]),
                            t,
                        ),
                    ]);
                    let b_ = self.mul_(vec![
                        self.sub_(&ze(&xx), &self.mul_(vec![sqd.clone(), ze(&yy)])),
                        self.pow_(
                            &self.sub_(&ze(&tk), &self.mul_(vec![sqd.clone(), ze(&uk)])),
                            t,
                        ),
                    ]);
                    let xt = self.div_(&self.add_(vec![a_.clone(), b_.clone()]), &self.int(2));
                    let yt = self.div_(
                        &self.sub_(&a_, &b_),
                        &self.mul_(vec![self.int(2), sqd.clone()]),
                    );
                    let s = self.affine(&p, &qv, &xt, &yt);
                    result.add(self, s.to_vec())?;
                }
                let nx = &xx * &tt + &dd * &uu * &yy;
                let ny = &xx * &uu + &yy * &tt;
                xx = nx;
                yy = ny;
            }
        }
        Ok(())
    }
    fn diop_solve_any(&self, eq: &Expr, params: Option<&[Expr]>) -> Result<Option<SolutionSet>> {
        let d = self.diop_eq(eq, None)?;
        for t in DiopType::ALL {
            if self.diop_matches(&d, t) {
                return self
                    .diop_type_solve(&d, t, params, super::Limit::Default)
                    .map(Some);
            }
        }
        Ok(None)
    }
}
