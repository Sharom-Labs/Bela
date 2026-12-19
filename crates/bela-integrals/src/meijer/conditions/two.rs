//! `_check_antecedents` of SymPy 1.14's meijerint.py: when the integral
//! of a product of two G functions over (0, oo) exists (Prudnikov 2.24.1,
//! with Luke's exponential-decay cases).
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::one::antecedents_1;
use super::simp::eval_cond;
use super::*;
use crate::assume::facts;
use crate::error::Error;
use crate::expr::Compound::{
    Equality as Eq, StrictGreaterThan as Gt, StrictLessThan as Lt, Unequality as Ne,
};
#[allow(unused_imports)]
use crate::prelude::*;

/// `_check_antecedents(g1, g2, x)`; `g1` has argument `sigma*x` and `g2`
/// has argument `omega*x`.
// The case table mirrors upstream line by line; keep it compact.
#[rustfmt::skip]
pub(crate) fn antecedents(c: &Context, g1: &G, g2: &G, sigma: &Expr, omega: &Expr) -> Result<Expr> {
    let lens = |g: &G| {
        (
            g.bm.len() as i64,
            g.an.len() as i64,
            (g.an.len() + g.ap.len()) as i64,
            (g.bm.len() + g.bq.len()) as i64,
        )
    };
    let (s, t, u, v) = lens(g1);
    let (m, n, p, q) = lens(g2);
    let rel = |k, a: &Expr, b: &Expr| c.relational(k, a, b);
    let b = |x: bool| c.boolean(x);
    let and = |v: Vec<Expr>| c.and_or(true, v);
    let or = |v: Vec<Expr>| c.and_or(false, v);
    let int = |x: i64| c.int(x);
    let pi = c.special(Special::Pi);
    let one = c.one();
    // bstar = s + t - (u + v)/2, cstar = m + n - (p + q)/2 (doubled here)
    let bstar2 = 2 * (s + t) - (u + v);
    let cstar2 = 2 * (m + n) - (p + q);
    let bstar = c.mj_rat(bstar2, 2);
    let cstar = c.mj_rat(cstar2, 2);
    let rho = c.add_(vec![g1.nu(c), c.mj_rat(u - v, 2), one.clone()]);
    let mu = c.add_(vec![g2.nu(c), c.mj_rat(p - q, 2), one.clone()]);
    let phi = q - p - (v - u);
    let eta = c.sub_(&c.sub_(&int(1 - (v - u)), &mu), &rho);
    let ua_omega = abs(c, &angle(c, omega));
    let ua_sigma = abs(c, &angle(c, sigma));
    let psi = c.div_(
        &c.add_(vec![c.mul_(vec![pi.clone(), int(q - m - n)]), ua_omega.clone()]),
        &int(q - p),
    );
    let theta = c.div_(
        &c.add_(vec![c.mul_(vec![pi.clone(), int(v - s - t)]), ua_sigma.clone()]),
        &int(v - u),
    );

    let c1 = {
        let mut ok = true;
        'outer: for g in [g1, g2] {
            for i in &g.an {
                for j in &g.bm {
                    let diff = c.sub_(i, j);
                    if facts(&diff).integer() == Some(true) && facts(&diff).positive() == Some(true)
                    {
                        ok = false;
                        break 'outer;
                    }
                }
            }
        }
        b(ok)
    };
    let mut v2 = vec![];
    for i in &g1.bm {
        for j in &g2.bm {
            v2.push(rel(Gt, &re(c, &c.add_(vec![one.clone(), i.clone(), j.clone()])), &c.zero())?);
        }
    }
    let c2 = and(v2)?;
    let mut v3 = vec![];
    for i in &g1.an {
        for j in &g2.an {
            v3.push(rel(Lt, &re(c, &c.add_(vec![one.clone(), i.clone(), j.clone()])), &int(2))?);
        }
    }
    let c3 = and(v3)?;
    let m32 = c.mj_rat(-3, 2);
    let endpoint = |params: &[Expr], factor: i64, sub: &Expr, shift: bool| -> Result<Expr> {
        let mut z = vec![];
        for i in params {
            let r = if shift {
                re(c, &c.add_(vec![one.clone(), i.clone()]))
            } else {
                re(c, i)
            };
            z.push(rel(
                Gt,
                &c.sub_(&c.mul_(vec![int(factor), r]), &re(c, sub)),
                &m32,
            )?);
        }
        and(z)
    };
    let c4 = endpoint(&g1.an, p - q, &mu, false)?;
    let c5 = endpoint(&g1.bm, p - q, &mu, true)?;
    let c6 = endpoint(&g2.an, u - v, &rho, false)?;
    let c7 = endpoint(&g2.bm, u - v, &rho, true)?;
    let inner = re(
        c,
        &c.add_(vec![
            c.mul_(vec![c.sub_(&rho, &one), int(q - p)]),
            int((v - u) * (q - p)),
            c.mul_(vec![c.sub_(&mu, &one), int(v - u)]),
        ]),
    );
    let two_inner = c.mul_(vec![int(2), inner]);
    let c8 = rel(Gt, &c.add_(vec![int(phi.abs()), two_inner.clone()]), &c.zero())?;
    let c9 = rel(Gt, &c.sub_(&int(phi.abs()), &two_inner), &c.zero())?;
    let bstar_pi = c.mul_(vec![bstar.clone(), pi.clone()]);
    let cstar_pi = c.mul_(vec![cstar.clone(), pi.clone()]);
    let c10 = rel(Lt, &ua_sigma, &bstar_pi)?;
    let c11 = rel(Eq, &ua_sigma, &bstar_pi)?;
    let c12 = rel(Lt, &ua_omega, &cstar_pi)?;
    let c13 = rel(Eq, &ua_omega, &cstar_pi)?;

    // c14
    let z0 = c.func_(
        Func::Exp,
        vec![c.mul_(vec![
            c.neg_(&c.add_(vec![bstar.clone(), cstar.clone()])),
            pi.clone(),
            c.imaginary_unit(),
        ])],
    );
    let zos = c.unpolarify(&c.div_(&c.mul_(vec![z0.clone(), omega.clone()]), sigma), false)?;
    let zso = c.unpolarify(&c.div_(&c.mul_(vec![z0, sigma.clone()]), omega), false)?;
    let mu_rho = c.add_(vec![mu.clone(), rho.clone()]);
    let re_vu = rel(Lt, &re(c, &c.add_(vec![mu_rho.clone(), int(v - u)])), &one)?;
    let re_qp = rel(Lt, &re(c, &c.add_(vec![mu_rho.clone(), int(q - p)])), &one)?;
    let c14 = if zos == c.div_(&one, &zso) {
        and(vec![
            b(phi == 0),
            b(bstar2 + cstar2 <= 2),
            or(vec![rel(Ne, &zos, &one)?, re_vu, re_qp])?,
        ])?
    } else {
        // `z != 1 and Abs(arg(1 - z)) < pi`
        let cond = |z: &Expr| -> Result<Expr> {
            if z.is_one() {
                return Ok(b(false));
            }
            rel(
                Lt,
                &abs(c, &c.func_(Func::Arg, vec![c.sub_(&one, z)])),
                &pi,
            )
        };
        let a = and(vec![
            b(phi == 0),
            b(bstar2 - 2 + cstar2 <= 0),
            or(vec![
                and(vec![rel(Ne, &zos, &one)?, cond(&zos)?])?,
                and(vec![re_vu, rel(Eq, &zos, &one)?])?,
            ])?,
        ])?;
        let alt = and(vec![
            b(phi == 0),
            b(cstar2 - 2 + bstar2 <= 0),
            or(vec![
                and(vec![rel(Ne, &zso, &one)?, cond(&zso)?])?,
                and(vec![re_qp, rel(Eq, &zso, &one)?])?,
            ])?,
        ])?;
        or(vec![a, alt])?
    };

    // c15: a NaN (or undecidable) comparison makes it False.
    let c15 = match c15(c, (m, n, p, q), (s, t, u, v), sigma, omega, &psi, &theta, &eta) {
        Ok(e) => e,
        Err(Error::Type(_) | Error::RelationalTruth(_)) => b(false),
        Err(e) => return Err(e),
    };

    let pos = |e: &Expr| facts(e).positive() == Some(true);
    let bpos = bstar2 > 0;
    let cpos = cstar2 > 0;
    let bnn = b(bstar2 >= 0);
    let cnn = b(cstar2 >= 0);
    let re_rho_lt1 = rel(Lt, &re(c, &rho), &one)?;
    let re_mu_lt1 = rel(Lt, &re(c, &mu), &one)?;
    let mut conds: Vec<Expr> = vec![];
    let add = |conds: &mut Vec<Expr>, v: Vec<Expr>| -> Result<()> {
        conds.push(and(v)?);
        Ok(())
    };
    let (c1, c2, c3, c4, c5, c6, c7) = (&c1, &c2, &c3, &c4, &c5, &c6, &c7);
    let (c10, c11, c12, c13) = (&c10, &c11, &c12, &c13);
    // 1
    add(&mut conds, vec![b(m * n * s * t != 0), b(bpos), b(cpos), c1.clone(), c2.clone(), c3.clone(), c10.clone(), c12.clone()])?;
    // 2
    add(&mut conds, vec![b(u == v), b(bstar2 == 0), b(cpos), b(pos(sigma)), re_rho_lt1.clone(), c1.clone(), c2.clone(), c3.clone(), c12.clone()])?;
    // 3
    add(&mut conds, vec![b(p == q), b(cstar2 == 0), b(bpos), b(pos(omega)), re_mu_lt1.clone(), c1.clone(), c2.clone(), c3.clone(), c10.clone()])?;
    // 4
    add(&mut conds, vec![
        b(p == q), b(u == v), b(bstar2 == 0), b(cstar2 == 0), b(pos(sigma)), b(pos(omega)),
        re_mu_lt1.clone(), re_rho_lt1.clone(), rel(Ne, sigma, omega)?, c1.clone(), c2.clone(), c3.clone(),
    ])?;
    // 5
    add(&mut conds, vec![
        b(p == q), b(u == v), b(bstar2 == 0), b(cstar2 == 0), b(pos(sigma)), b(pos(omega)),
        rel(Lt, &re(c, &mu_rho), &one)?, rel(Ne, omega, sigma)?, c1.clone(), c2.clone(), c3.clone(),
    ])?;
    // 6
    add(&mut conds, vec![b(p > q), b(s > 0), b(bpos), cnn.clone(), c1.clone(), c2.clone(), c3.clone(), c5.clone(), c10.clone(), c13.clone()])?;
    // 7
    add(&mut conds, vec![b(p < q), b(t > 0), b(bpos), cnn.clone(), c1.clone(), c2.clone(), c3.clone(), c4.clone(), c10.clone(), c13.clone()])?;
    // 8
    add(&mut conds, vec![b(u > v), b(m > 0), b(cpos), bnn.clone(), c1.clone(), c2.clone(), c3.clone(), c7.clone(), c11.clone(), c12.clone()])?;
    // 9
    add(&mut conds, vec![b(u < v), b(n > 0), b(cpos), bnn.clone(), c1.clone(), c2.clone(), c3.clone(), c6.clone(), c11.clone(), c12.clone()])?;
    // 10
    add(&mut conds, vec![b(p > q), b(u == v), b(bstar2 == 0), cnn.clone(), b(pos(sigma)), re_rho_lt1.clone(), c1.clone(), c2.clone(), c3.clone(), c5.clone(), c13.clone()])?;
    // 11
    add(&mut conds, vec![b(p < q), b(u == v), b(bstar2 == 0), cnn.clone(), b(pos(sigma)), re_rho_lt1.clone(), c1.clone(), c2.clone(), c3.clone(), c4.clone(), c13.clone()])?;
    // 12
    add(&mut conds, vec![b(p == q), b(u > v), bnn.clone(), b(cstar2 == 0), b(pos(omega)), re_mu_lt1.clone(), c1.clone(), c2.clone(), c3.clone(), c7.clone(), c11.clone()])?;
    // 13
    add(&mut conds, vec![b(p == q), b(u < v), bnn.clone(), b(cstar2 == 0), b(pos(omega)), re_mu_lt1.clone(), c1.clone(), c2.clone(), c3.clone(), c6.clone(), c11.clone()])?;
    // 14
    add(&mut conds, vec![b(p < q), b(u > v), bnn.clone(), cnn.clone(), c1.clone(), c2.clone(), c3.clone(), c4.clone(), c7.clone(), c11.clone(), c13.clone()])?;
    // 15
    add(&mut conds, vec![b(p > q), b(u < v), bnn.clone(), cnn.clone(), c1.clone(), c2.clone(), c3.clone(), c5.clone(), c6.clone(), c11.clone(), c13.clone()])?;
    // 16
    add(&mut conds, vec![b(p > q), b(u > v), bnn.clone(), cnn.clone(), c1.clone(), c2.clone(), c3.clone(), c5.clone(), c7.clone(), c8.clone(), c11.clone(), c13.clone(), c14.clone()])?;
    // 17
    add(&mut conds, vec![b(p < q), b(u < v), bnn.clone(), cnn.clone(), c1.clone(), c2.clone(), c3.clone(), c4.clone(), c6.clone(), c9.clone(), c11.clone(), c13.clone(), c14.clone()])?;
    // 18
    add(&mut conds, vec![b(t == 0), b(s > 0), b(bpos), b(phi > 0), c1.clone(), c2.clone(), c10.clone()])?;
    // 19
    add(&mut conds, vec![b(s == 0), b(t > 0), b(bpos), b(phi < 0), c1.clone(), c3.clone(), c10.clone()])?;
    // 20
    add(&mut conds, vec![b(n == 0), b(m > 0), b(cpos), b(phi < 0), c1.clone(), c2.clone(), c12.clone()])?;
    // 21
    add(&mut conds, vec![b(m == 0), b(n > 0), b(cpos), b(phi > 0), c1.clone(), c3.clone(), c12.clone()])?;
    // 22
    add(&mut conds, vec![b(s * t == 0), b(bpos), b(cpos), c1.clone(), c2.clone(), c3.clone(), c10.clone(), c12.clone()])?;
    // 23
    add(&mut conds, vec![b(m * n == 0), b(bpos), b(cpos), c1.clone(), c2.clone(), c3.clone(), c10.clone(), c12.clone()])?;
    // Luke's exponential-decay cases E1--E4.
    let mt1_exists = antecedents_1(c, g1, sigma, true)?;
    let mt2_exists = antecedents_1(c, g2, omega, true)?;
    add(&mut conds, vec![mt2_exists.clone(), b(t == 0), b(u < s), b(bpos), c10.clone(), c1.clone(), c2.clone(), c3.clone()])?;
    add(&mut conds, vec![mt2_exists, b(s == 0), b(v < t), b(bpos), c10.clone(), c1.clone(), c2.clone(), c3.clone()])?;
    add(&mut conds, vec![mt1_exists.clone(), b(n == 0), b(p < m), b(cpos), c12.clone(), c1.clone(), c2.clone(), c3.clone()])?;
    add(&mut conds, vec![mt1_exists, b(m == 0), b(q < n), b(cpos), c12.clone(), c1.clone(), c2.clone(), c3.clone()])?;

    // Short-circuit if this worked: the rest are corner cases.
    let r = or(conds.clone())?;
    if !is_false(&eval_cond(c, &r)?) {
        return Ok(r);
    }
    let bneg = bstar2 < 0;
    let cneg = cstar2 < 0;
    let lt_mul = |k: i64| -> Result<Expr> { rel(Lt, &ua_omega, &c.mul_(vec![int(k), pi.clone()])) };
    let lt_mul_s = |k: Expr| -> Result<Expr> { rel(Lt, &ua_sigma, &c.mul_(vec![k, pi.clone()])) };
    let (c14, c15) = (&c14, &c15);
    let cstar_lt = rel(Lt, &cstar_pi, &ua_omega)?;
    let bstar_lt = rel(Lt, &bstar_pi, &ua_sigma)?;
    // 24
    add(&mut conds, vec![b(m + n > p), b(t == 0), b(phi == 0), b(s > 0), b(bpos), b(cneg), lt_mul(m + n - p + 1)?, c1.clone(), c2.clone(), c10.clone(), c14.clone(), c15.clone()])?;
    // 25
    add(&mut conds, vec![b(m + n > q), b(s == 0), b(phi == 0), b(t > 0), b(bpos), b(cneg), lt_mul(m + n - q + 1)?, c1.clone(), c3.clone(), c10.clone(), c14.clone(), c15.clone()])?;
    // 26
    add(&mut conds, vec![b(p == q - 1), b(t == 0), b(phi == 0), b(s > 0), b(bpos), cnn.clone(), cstar_lt.clone(), c1.clone(), c2.clone(), c10.clone(), c14.clone(), c15.clone()])?;
    // 27
    add(&mut conds, vec![b(p == q + 1), b(s == 0), b(phi == 0), b(t > 0), b(bpos), cnn.clone(), cstar_lt.clone(), c1.clone(), c3.clone(), c10.clone(), c14.clone(), c15.clone()])?;
    // 28
    add(&mut conds, vec![b(p < q - 1), b(t == 0), b(phi == 0), b(s > 0), b(bpos), cnn.clone(), cstar_lt.clone(), lt_mul(m + n - p + 1)?, c1.clone(), c2.clone(), c10.clone(), c14.clone(), c15.clone()])?;
    // 29
    add(&mut conds, vec![b(p > q + 1), b(s == 0), b(phi == 0), b(t > 0), b(bpos), cnn.clone(), cstar_lt, lt_mul(m + n - q + 1)?, c1.clone(), c3.clone(), c10.clone(), c14.clone(), c15.clone()])?;
    // 30
    add(&mut conds, vec![b(n == 0), b(phi == 0), b(s + t > 0), b(m > 0), b(cpos), b(bneg), lt_mul_s(int(s + t - u + 1))?, c1.clone(), c2.clone(), c12.clone(), c14.clone(), c15.clone()])?;
    // 31
    add(&mut conds, vec![b(m == 0), b(phi == 0), b(s + t > v), b(n > 0), b(cpos), b(bneg), lt_mul_s(int(s + t - v + 1))?, c1.clone(), c3.clone(), c12.clone(), c14.clone(), c15.clone()])?;
    let bstar_p1 = c.mj_rat(bstar2 + 2, 2);
    // 32
    add(&mut conds, vec![b(n == 0), b(phi == 0), b(u == v - 1), b(m > 0), b(cpos), bnn.clone(), bstar_lt.clone(), lt_mul_s(bstar_p1.clone())?, c1.clone(), c2.clone(), c12.clone(), c14.clone(), c15.clone()])?;
    // 33
    add(&mut conds, vec![b(m == 0), b(phi == 0), b(u == v + 1), b(n > 0), b(cpos), bnn.clone(), bstar_lt.clone(), lt_mul_s(bstar_p1)?, c1.clone(), c3.clone(), c12.clone(), c14.clone(), c15.clone()])?;
    // 34
    add(&mut conds, vec![b(n == 0), b(phi == 0), b(u < v - 1), b(m > 0), b(cpos), bnn.clone(), bstar_lt.clone(), lt_mul_s(int(s + t - u + 1))?, c1.clone(), c2.clone(), c12.clone(), c14.clone(), c15.clone()])?;
    // 35
    add(&mut conds, vec![b(m == 0), b(phi == 0), b(u > v + 1), b(n > 0), b(cpos), bnn, bstar_lt, lt_mul_s(int(s + t - v + 1))?, c1.clone(), c3.clone(), c12.clone(), c14.clone(), c15.clone()])?;
    or(conds)
}

#[allow(clippy::too_many_arguments)]
fn c15(
    c: &Context,
    (_m, _n, p, q): (i64, i64, i64, i64),
    (_s, _t, u, v): (i64, i64, i64, i64),
    sigma: &Expr,
    omega: &Expr,
    psi: &Expr,
    theta: &Expr,
    eta: &Expr,
) -> Result<Expr> {
    let rel = |k, a: &Expr, b: &Expr| c.relational(k, a, b);
    let and = |v: Vec<Expr>| c.and_or(true, v);
    let one = c.one();
    let zero = c.zero();
    // `1/(q - p)` with Python-sized SymPy Integers: 1/0 is zoo.
    let inv = |d: i64| c.div_(&one, &c.int(d));
    let wq = c.mul_(vec![c.int(q - p), c.pow_(&abs(c, omega), &inv(q - p))]);
    let sv = c.mul_(vec![c.int(v - u), c.pow_(&abs(c, sigma), &inv(v - u))]);
    let lambda_c = c.add_(vec![
        c.mul_(vec![wq.clone(), c.func_(Func::Cos, vec![psi.clone()])]),
        c.mul_(vec![sv.clone(), c.func_(Func::Cos, vec![theta.clone()])]),
    ]);
    let positive = rel(Compound::StrictGreaterThan, &lambda_c, &zero)?;
    if !is_false(&super::simp::eval_cond(c, &positive)?) {
        return Ok(positive);
    }
    let lambda_s0 = |c1: &Expr, c2: &Expr| {
        c.add_(vec![
            c.mul_(vec![
                c1.clone(),
                wq.clone(),
                c.func_(Func::Sin, vec![psi.clone()]),
            ]),
            c.mul_(vec![
                c2.clone(),
                sv.clone(),
                c.func_(Func::Sin, vec![theta.clone()]),
            ]),
        ])
    };
    let ua_s = angle(c, sigma);
    let ua_o = angle(c, omega);
    let sign = |e: &Expr| c.func_(Func::Sign, vec![e.clone()]);
    let (pl, mi) = (c.one(), c.int(-1));
    let lambda_s = c.piecewise(
        vec![
            (
                c.mul_(vec![lambda_s0(&pl, &pl), lambda_s0(&mi, &mi)]),
                and(vec![
                    rel(Compound::Equality, &ua_s, &zero)?,
                    rel(Compound::Equality, &ua_o, &zero)?,
                ])?,
            ),
            (
                c.mul_(vec![
                    lambda_s0(&sign(&ua_o), &pl),
                    lambda_s0(&sign(&ua_o), &mi),
                ]),
                and(vec![
                    rel(Compound::Equality, &ua_s, &zero)?,
                    rel(Compound::Unequality, &ua_o, &zero)?,
                ])?,
            ),
            (
                c.mul_(vec![
                    lambda_s0(&pl, &sign(&ua_s)),
                    lambda_s0(&mi, &sign(&ua_s)),
                ]),
                and(vec![
                    rel(Compound::Unequality, &ua_s, &zero)?,
                    rel(Compound::Equality, &ua_o, &zero)?,
                ])?,
            ),
            (lambda_s0(&sign(&ua_o), &sign(&ua_s)), c.boolean(true)),
        ],
        true,
    );
    let tmp = vec![
        positive,
        and(vec![
            rel(Compound::Equality, &lambda_c, &zero)?,
            rel(Compound::Unequality, &lambda_s, &zero)?,
            rel(Compound::StrictGreaterThan, &re(c, eta), &c.int(-1))?,
        ])?,
        and(vec![
            rel(Compound::Equality, &lambda_c, &zero)?,
            rel(Compound::Equality, &lambda_s, &zero)?,
            rel(Compound::StrictGreaterThan, &re(c, eta), &zero)?,
        ])?,
    ];
    c.and_or(false, tmp)
}
