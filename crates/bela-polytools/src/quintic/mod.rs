//! `roots_quintic(f)` (`sympy/polys/polyroots.py`, with `PolyQuintic` of
//! `sympy/polys/polyquinticconst.py`, after Dummit's "Solving solvable
//! quintics"): the roots of a solvable irreducible quintic with rational
//! coefficients in radicals, `[]` for one that is reducible or not
//! solvable.
#[allow(unused_imports)]
use crate::prelude::*;

mod tables;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::build::evalf::EvalfOptions;
use crate::build::power_options::Combine;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func};
use crate::poly::Poly;
use tables::*;

type Terms = &'static [(u8, u8, u8, u8, i64)];

fn pw(b: &BigRational, e: u8) -> BigRational {
    num_traits::pow(b.clone(), e as usize)
}

/// `PolyQuintic(f)` for `f = x**5 + p*x**3 + q*x**2 + r*x + s`: its
/// coefficient polynomials evaluated at rational `p, q, r, s`.
struct Quintic {
    p: BigRational,
    q: BigRational,
    r: BigRational,
    s: BigRational,
}

impl Quintic {
    fn value(&self, t: Terms) -> BigRational {
        let mut v = BigRational::zero();
        for &(ep, eq, er, es, k) in t {
            v += BigRational::from_integer(BigInt::from(k))
                * pw(&self.p, ep)
                * pw(&self.q, eq)
                * pw(&self.r, er)
                * pw(&self.s, es);
        }
        v
    }

    /// `Poly(cs, x).eval(theta)`: `cs[0]` is the leading coefficient.
    fn eval(&self, cs: [Terms; 6], theta: &BigRational) -> BigRational {
        let mut v = BigRational::zero();
        for t in cs {
            v = v * theta + self.value(t);
        }
        v
    }

    /// The coefficients of `f20`, highest degree first.
    fn f20(&self) -> Vec<BigRational> {
        [F20_6, F20_5, F20_4, F20_3, F20_2, F20_1, F20_0]
            .into_iter()
            .map(|t| self.value(t))
            .collect()
    }
}

const B: [[Terms; 6]; 4] = [
    [B1_0, B1_1, B1_2, B1_3, B1_4, B1_5],
    [B2_0, B2_1, B2_2, B2_3, B2_4, B2_5],
    [B3_0, B3_1, B3_2, B3_3, B3_4, B3_5],
    [B4_0, B4_1, B4_2, B4_3, B4_4, B4_5],
];
const O: [Terms; 6] = [O_0, O_1, O_2, O_3, O_4, O_5];
const A: [Terms; 6] = [A_0, A_1, A_2, A_3, A_4, A_5];
const C: [Terms; 6] = [C_0, C_1, C_2, C_3, C_4, C_5];

fn ev(e: crate::build::evalf::EvalfError) -> Error {
    Error::Unsupported(format!("roots_quintic: {e:?}"))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuinticContextInternal {
    fn q_rat(&self, r: &BigRational) -> Expr;
    /// `expr.n(n)`.
    fn q_n(&self, e: &Expr, n: i64) -> Result<Expr>;
    /// `_quintic_simplify(expr)`: `together(cancel(powsimp(expr)))`.
    fn quintic_simplify(&self, e: &Expr) -> Result<Expr>;
    /// `comp(z, 0, tol)`: `abs(z) <= tol`.
    fn q_comp0(&self, z: &Expr, tol: &Expr) -> Result<bool>;
    /// `roots_quintic(f)`.
    fn roots_quintic(&self, f: &Poly) -> Result<Vec<Expr>>;
    /// The radical part of `roots_quintic`, from the rational values of
    /// `PolyQuintic`: `T[1..4]`, `l0`, `order` and `uv`.
    #[allow(clippy::too_many_arguments)]
    fn roots_quintic_radicals(
        &self,
        coeff_4: &BigRational,
        d: &BigRational,
        t: [BigRational; 4],
        l0: Expr,
        order: BigRational,
        u: BigRational,
        v: BigRational,
    ) -> Result<Vec<Expr>>;
    /// `Poly(x**5 + ...)` with the rational coefficients `cs`.
    fn quintic_poly(&self, cs: &[BigRational], x: &Expr) -> Result<Poly>;
    /// The poly over `QQ` in `x` with coefficients `cs`, highest first.
    fn rational_poly(&self, cs: &[BigRational], x: &Expr) -> Result<Poly>;
}

impl QuinticContextInternal for crate::Context {
    fn q_rat(&self, r: &BigRational) -> Expr {
        self.big_rational(r)
    }
    fn q_n(&self, e: &Expr, n: i64) -> Result<Expr> {
        self.evalf(e, n, &EvalfOptions::default()).map_err(ev)
    }
    fn quintic_simplify(&self, e: &Expr) -> Result<Expr> {
        let e = crate::ext::simplify::powsimp(self, e, false, Combine::All, false)?;
        let e = self.cancel(&e, &[])?;
        self.together(&e)
    }
    fn q_comp0(&self, z: &Expr, tol: &Expr) -> Result<bool> {
        if z.is_zero() {
            return Ok(true);
        }
        let a = self.func_(Func::Abs, vec![z.clone()]);
        match (a.as_number(), tol.as_number()) {
            (Some(a), Some(t)) => Ok(a.cmp_value(t) != std::cmp::Ordering::Greater),
            _ => Err(Error::Type(format!(
                "cannot determine truth value of Relational: {a} <= {tol}"
            ))),
        }
    }
    fn roots_quintic(&self, f: &Poly) -> Result<Vec<Expr>> {
        let cs = self.poly_all_coeffs(f)?;
        if cs.len() != 6 {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 6, got {})",
                cs.len()
            )));
        }
        let rat = |c: &Expr| c.as_number().and_then(|n| n.to_big_rational());
        let Some(mut c) = cs.iter().map(rat).collect::<Option<Vec<BigRational>>>() else {
            return Ok(vec![]);
        };
        let x = f.gens[0].clone();
        let mut f = f.clone();
        if !c[0].is_one() {
            // Poly(f / coeff_5)
            let lc = c[0].clone();
            for v in c.iter_mut() {
                *v /= &lc;
            }
            f = self.quintic_poly(&c, &x)?;
        }
        let coeff_4 = c[1].clone();
        let r = |n: i64, d: i64| BigRational::new(BigInt::from(n), BigInt::from(d));
        let (p_, q_, r_, s_) = (&c[2], &c[3], &c[4], &c[5]);
        let (p, q, rr, s) = if coeff_4.is_zero() {
            (p_.clone(), q_.clone(), r_.clone(), s_.clone())
        } else {
            let a = &coeff_4;
            let pqrs = (
                p_ - r(2, 5) * a * a,
                q_ - r(3, 5) * a * p_ + r(4, 25) * pw(a, 3),
                r_ - r(2, 5) * a * q_ + r(3, 25) * pw(a, 2) * p_ - r(3, 125) * pw(a, 4),
                s_ - r(1, 5) * a * r_ + r(1, 25) * pw(a, 2) * q_ - r(1, 125) * pw(a, 3) * p_
                    + r(4, 3125) * pw(a, 5),
            );
            let mono = [
                BigRational::one(),
                BigRational::zero(),
                pqrs.0.clone(),
                pqrs.1.clone(),
                pqrs.2.clone(),
                pqrs.3.clone(),
            ];
            f = self.quintic_poly(&mono, &x)?;
            pqrs
        };
        let quintic = Quintic {
            p,
            q: q.clone(),
            r: rr,
            s,
        };
        if !self.poly_is_irreducible(&f)? {
            return Ok(vec![]);
        }
        let f20 = self.rational_poly(&quintic.f20(), &x)?;
        if self.poly_is_irreducible(&f20)? {
            return Ok(vec![]);
        }
        // the root of the first linear factor of f20
        let (_, factors) = self.poly_factor_list_pub(&f20)?;
        let mut theta = None;
        for (g, _) in &factors {
            let gc = self.poly_all_coeffs(g)?;
            if gc.len() == 2 {
                let (a, b) = (rat(&gc[0]), rat(&gc[1]));
                if let (Some(a), Some(b)) = (a, b) {
                    theta = Some(-b / a);
                    break;
                }
            }
        }
        let theta = theta.ok_or_else(|| {
            Error::Unsupported("roots_quintic: f20 has no rational linear factor".into())
        })?;
        let d = match self.poly_discriminant(&f)? {
            Err(e) => rat(&e),
            Ok(p) => rat(&self.poly_as_expr(&p)),
        }
        .ok_or_else(|| Error::Unsupported("roots_quintic: discriminant".into()))?;
        let ff = quintic.value(F);
        if ff.is_zero() || d.is_zero() {
            return Err(Error::Unsupported("roots_quintic: F or d is zero".into()));
        }
        let two_f = BigRational::from_integer(2.into()) * &ff;
        let t = |i: usize, with_d: bool| {
            let v = quintic.eval(B[i - 1], &theta);
            if with_d {
                v / (&two_f * &d)
            } else {
                v / &two_f
            }
        };
        let t1 = -t(1, false);
        let (t2, t3, t4) = (t(2, true), t(3, false), t(4, true));
        let l0 = self.q_rat(&(quintic.eval(A, &theta) / &ff));
        let order = quintic.eval(O, &theta) / (&d * &ff);
        let u = q * r(-25, 2);
        let v = quintic.eval(C, &theta) / (&two_f * &d);
        self.roots_quintic_radicals(&coeff_4, &d, [t1, t2, t3, t4], l0, order, u, v)
    }
    #[allow(clippy::too_many_arguments)]
    fn roots_quintic_radicals(
        &self,
        coeff_4: &BigRational,
        d: &BigRational,
        t: [BigRational; 4],
        l0: Expr,
        order: BigRational,
        u: BigRational,
        v: BigRational,
    ) -> Result<Vec<Expr>> {
        let i = self.imaginary_unit();
        let half = self.rat(crate::Integer::from(1), crate::Integer::from(2));
        let sqrt = |e: &Expr| self.pow_(e, &half);
        let n = |e: &Expr| self.q_n(e, 15);
        let int = |k: i64| self.int(k);
        let ratx = |a: i64, b: i64| self.rat(crate::Integer::from(a), crate::Integer::from(b));
        let five = int(5);
        let s5 = sqrt(&five);
        // zeta1..4, the fifth roots of unity
        let zeta1 = self.add_(vec![
            ratx(-1, 4),
            self.div_(&s5, &int(4)),
            self.mul_(vec![
                i.clone(),
                sqrt(&self.add_(vec![self.div_(&s5, &int(8)), ratx(5, 8)])),
            ]),
        ]);
        let zeta2 = self.add_(vec![
            self.div_(&self.neg_(&s5), &int(4)),
            ratx(-1, 4),
            self.mul_(vec![
                i.clone(),
                sqrt(&self.add_(vec![self.div_(&self.neg_(&s5), &int(8)), ratx(5, 8)])),
            ]),
        ]);
        let zeta3 = self.sub_(
            &self.sub_(&self.div_(&self.neg_(&s5), &int(4)), &ratx(1, 4)),
            &self.mul_(vec![
                i.clone(),
                sqrt(&self.add_(vec![self.div_(&self.neg_(&s5), &int(8)), ratx(5, 8)])),
            ]),
        );
        let zeta4 = self.sub_(
            &self.add_(vec![ratx(-1, 4), self.div_(&s5, &int(4))]),
            &self.mul_(vec![
                i.clone(),
                sqrt(&self.add_(vec![self.div_(&s5, &int(8)), ratx(5, 8)])),
            ]),
        );
        let [t1, t2, t3, t4] = t.map(|v| self.q_rat(&v));
        let delta = sqrt(&self.q_rat(d));
        let tol = self.float(1e-10);
        let alpha = self.add_(vec![t1.clone(), self.mul_(vec![t2.clone(), delta.clone()])]);
        let alpha_bar = self.sub_(&t1, &self.mul_(vec![t2, delta.clone()]));
        let beta = self.add_(vec![t3.clone(), self.mul_(vec![t4.clone(), delta.clone()])]);
        let beta_bar = self.sub_(&t3, &self.mul_(vec![t4, delta.clone()]));
        let disc = self.sub_(&self.pow_(&alpha, &int(2)), &self.mul_(vec![int(4), beta]));
        let disc_bar = self.sub_(
            &self.pow_(&alpha_bar, &int(2)),
            &self.mul_(vec![int(4), beta_bar]),
        );
        let two = int(2);
        let l = |a: &Expr, sd: Expr| {
            self.quintic_simplify(&self.div_(&self.add_(vec![self.neg_(a), sd]), &two))
        };
        let l1 = l(&alpha, sqrt(&disc))?;
        let l4 = l(&alpha, self.neg_(&sqrt(&disc)))?;
        let mut l2 = l(&alpha_bar, sqrt(&disc_bar))?;
        let mut l3 = l(&alpha_bar, self.neg_(&sqrt(&disc_bar)))?;
        let order = n(&self.q_rat(&order))?;
        let test = self.sub_(
            &self.mul_(vec![order, n(&delta)?]),
            &self.mul_(vec![
                self.sub_(&n(&l1)?, &n(&l4)?),
                self.sub_(&n(&l2)?, &n(&l3)?),
            ]),
        );
        if !self.q_comp0(&test, &tol)? {
            std::mem::swap(&mut l2, &mut l3);
        }
        let comb = |ls: [&Expr; 4]| {
            self.add_(vec![
                l0.clone(),
                self.mul_(vec![ls[0].clone(), zeta1.clone()]),
                self.mul_(vec![ls[1].clone(), zeta2.clone()]),
                self.mul_(vec![ls[2].clone(), zeta3.clone()]),
                self.mul_(vec![ls[3].clone(), zeta4.clone()]),
            ])
        };
        let rs = [
            comb([&l1, &l2, &l3, &l4]),
            comb([&l3, &l1, &l4, &l2]),
            comb([&l2, &l4, &l1, &l3]),
            comb([&l4, &l3, &l2, &l1]),
        ];
        let mut rs_ri = vec![];
        for r in &rs {
            let r = self.quintic_simplify(r)?;
            rs_ri.push(self.as_real_imag_pub(&r)?);
        }
        // [factor(i) for i in _vsolve(x**5 - a - I*b, x)], in z
        let z = self.symbol("z");
        let x0 = self.pow_(&z, &ratx(1, 5));
        let x1 = sqrt(&int(2));
        let x2 = s5.clone();
        let x3 = sqrt(&self.sub_(&five, &x2));
        let x4 = self.mul_(vec![i.clone(), x2.clone()]);
        let x5 = self.add_(vec![x4.clone(), i.clone()]);
        let x6 = self.div_(&self.mul_(vec![i.clone(), x0.clone()]), &int(4));
        let x7 = self.mul_(vec![
            x1.clone(),
            sqrt(&self.add_(vec![x2.clone(), five.clone()])),
        ]);
        let sol = [
            x0.clone(),
            self.neg_(&self.mul_(vec![
                x6.clone(),
                self.sub_(&self.mul_(vec![x1.clone(), x3.clone()]), &x5),
            ])),
            self.mul_(vec![
                x6.clone(),
                self.add_(vec![self.mul_(vec![x1.clone(), x3.clone()]), x5.clone()]),
            ]),
            self.neg_(&self.mul_(vec![
                x6.clone(),
                self.add_(vec![x4.clone(), x7.clone(), self.neg_(&i)]),
            ])),
            self.mul_(vec![
                x6.clone(),
                self.add_(vec![self.neg_(&x4), x7.clone(), i.clone()]),
            ]),
        ];
        let mut res: Vec<Vec<Expr>> = vec![vec![]; 4];
        let mut res_n: Vec<Vec<Expr>> = vec![vec![]; 4];
        for s in &sol {
            for (k, (re, im)) in rs_ri.iter().enumerate() {
                let zk = self.add_(vec![re.clone(), self.mul_(vec![i.clone(), im.clone()])]);
                let map: crate::hash::ExprMap<Expr> = [(z.clone(), zk)].into_iter().collect();
                res[k].push(self.quintic_simplify(&self.xreplace_one(s, &map))?);
            }
        }
        for (row, row_n) in res.iter_mut().zip(res_n.iter_mut()).take(4) {
            for r in row.iter_mut().take(5) {
                row_n.push(n(r)?);
                *r = self.quintic_simplify(r)?;
            }
        }
        let r1 = res[0][0].clone();
        let r1_n = res_n[0][0].clone();
        let mut r4 = None;
        for j in 0..5 {
            let im = self.func_(
                Func::Im,
                vec![self.mul_(vec![r1_n.clone(), res_n[3][j].clone()])],
            );
            if self.q_comp0(&im, &tol)? {
                r4 = Some(res[3][j].clone());
                break;
            }
        }
        let r4 = r4.ok_or_else(|| {
            Error::Unsupported("roots_quintic: no conjugate root (UnboundLocalError)".into())
        })?;
        let (u, v) = (n(&self.q_rat(&u))?, n(&self.q_rat(&v))?);
        let vds5 = self.mul_(vec![v, delta.clone(), s5.clone()]);
        let testplus = n(&self.add_(vec![u.clone(), vds5.clone()]))?;
        let testminus = n(&self.sub_(&u, &vds5))?;
        let r4_n = n(&r4)?;
        let sq = |e: &Expr| self.pow_(e, &int(2));
        let mut r23 = None;
        'outer: for a in 0..5 {
            let r2t = &res_n[1][a];
            for b in 0..5 {
                let r3t = &res_n[2][b];
                let e1 = self.sub_(
                    &self.add_(vec![
                        self.mul_(vec![r1_n.clone(), sq(r2t)]),
                        self.mul_(vec![r4_n.clone(), sq(r3t)]),
                    ]),
                    &testplus,
                );
                if !self.q_comp0(&n(&e1)?, &tol)? {
                    continue;
                }
                let e2 = self.sub_(
                    &self.add_(vec![
                        self.mul_(vec![r3t.clone(), sq(&r1_n)]),
                        self.mul_(vec![r2t.clone(), sq(&r4_n)]),
                    ]),
                    &testminus,
                );
                if self.q_comp0(&n(&e2)?, &tol)? {
                    r23 = Some((res[1][a].clone(), res[2][b].clone()));
                    break 'outer;
                }
            }
        }
        // fall back to normal solve
        let Some((r2, r3)) = r23 else {
            return Ok(vec![]);
        };
        let root = |zs: [&Expr; 4]| {
            self.div_(
                &self.add_(vec![
                    self.mul_(vec![r1.clone(), zs[0].clone()]),
                    self.mul_(vec![r2.clone(), zs[1].clone()]),
                    self.mul_(vec![r3.clone(), zs[2].clone()]),
                    self.mul_(vec![r4.clone(), zs[3].clone()]),
                ]),
                &five,
            )
        };
        let mut result = vec![
            self.div_(
                &self.add_(vec![r1.clone(), r2.clone(), r3.clone(), r4.clone()]),
                &five,
            ),
            root([&zeta4, &zeta3, &zeta2, &zeta1]),
            root([&zeta3, &zeta1, &zeta4, &zeta2]),
            root([&zeta2, &zeta4, &zeta1, &zeta3]),
            root([&zeta1, &zeta2, &zeta3, &zeta4]),
        ];
        // the roots must be distinct
        let mut saw: Vec<Expr> = vec![];
        for r in &result {
            let r = self.q_n(r, 2)?;
            if saw.contains(&r) {
                return Ok(vec![]);
            }
            saw.push(r);
        }
        if !coeff_4.is_zero() {
            let shift = self.q_rat(&(coeff_4 / BigRational::from_integer(5.into())));
            result = result.iter().map(|r| self.sub_(r, &shift)).collect();
        }
        Ok(result)
    }
    fn quintic_poly(&self, cs: &[BigRational], x: &Expr) -> Result<Poly> {
        self.rational_poly(cs, x)
    }
    fn rational_poly(&self, cs: &[BigRational], x: &Expr) -> Result<Poly> {
        let n = cs.len() - 1;
        let terms: Vec<Expr> = cs
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let xp = self.pow_(x, &self.int((n - i) as i64));
                self.mul_(vec![self.big_rational(c), xp])
            })
            .collect();
        self.poly_new(&self.add_(terms), std::slice::from_ref(x), None)
    }
}
