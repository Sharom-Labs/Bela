//! `sympy/solvers/ode/hypergeometric.py`: second order linear ODEs with
//! `2F1` solutions (`2nd_hypergeometric`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::problem::{OdeProblem, constant_exclusions, numbered_symbols};
use super::single::Matched;
use super::util::*;
use crate::Result;
use crate::assume::facts;
use crate::build::predicates::ExprKind;
use crate::expr::{Context, Expr, Node};
use crate::number::Number;
use bela_polytools::roots::RootsOpts;

/// The match of `match_2nd_2F1_hypergeometric` with `A` and `B`.
#[derive(Clone, Debug)]
pub struct Match2F1 {
    pub a: Expr,
    pub b: Expr,
    pub c: Expr,
    pub k: Expr,
    pub mobius: Expr,
    pub big_a: Expr,
    pub big_b: Expr,
}

/// `match_2nd_hypergeometric(eq, func)`: `[A, B]` of `f'' + A f' + B f`.
fn match_2nd_hypergeometric(c: &Context, eq: &Expr, func: &Expr) -> Result<Option<(Expr, Expr)>> {
    let x = &func.args()[0];
    let df = diff(c, func, x)?;
    let d2f = diffn(c, func, x, 2)?;
    let ex = [func.clone(), df.clone(), d2f.clone()];
    let a3 = wild(c, "a3", &ex)?;
    let b3 = wild(c, "b3", &ex)?;
    let c3 = wild(c, "c3", &ex)?;
    let deq = add(c, vec![m2(c, &a3, &d2f), m2(c, &b3, &df), m2(c, &c3, func)]);
    let gens = [d2f.clone(), df.clone(), func.clone()];
    let mut r = mtch(c, &collect(c, eq, &gens, None)?, &deq)?;
    if let Some(m) = &r {
        if !m
            .0
            .iter()
            .all(|(_, v)| super::series::is_polynomial_all(c, v))
        {
            let (n, _) = numer_denom(c, eq);
            let eq = expand(c, &n)?;
            r = mtch(c, &collect(c, &eq, &gens, None)?, &deq)?;
        }
    }
    let Some(r) = r else { return Ok(None) };
    let ra3 = get0(c, &r, &a3);
    if ra3.is_zero() {
        return Ok(None);
    }
    Ok(Some((
        cancel(c, &div(c, &get0(c, &r, &b3), &ra3))?,
        cancel(c, &div(c, &get0(c, &r, &c3), &ra3))?,
    )))
}

/// `_power_counting`: the powers of `x` in `exprs`, with 0.
fn power_counting(c: &Context, exprs: &[Expr], x: &Expr, out: &mut Vec<Expr>) {
    if out.is_empty() {
        out.push(c.zero());
    }
    for val in exprs {
        if has(val, x) {
            if let Node::Pow([b, e]) = val.node() {
                if b == x {
                    if !out.contains(e) {
                        out.push(e.clone());
                    }
                    continue;
                }
            }
            if val == x {
                if !out.contains(&c.one()) {
                    out.push(c.one());
                }
                continue;
            }
            power_counting(c, &args(val), x, out);
        }
    }
}

/// `gcd(numbers)`: for rationals, the numerators' gcd over the
/// denominators' lcm.
fn gcd_numbers(c: &Context, v: &[Expr]) -> Expr {
    fn g(a: i64, b: i64) -> i64 {
        if b == 0 { a.abs() } else { g(b, a % b) }
    }
    let mut num = 0i64;
    let mut den = 1i64;
    for e in v {
        let (p, q) = match e.as_number() {
            Some(Number::Integer(i)) => match i.to_i64() {
                Some(p) => (p, 1),
                None => return c.one(),
            },
            Some(Number::Rational(_)) => {
                let (n, d) = numer_denom(c, e);
                match (
                    n.as_number().and_then(num_to_i64),
                    d.as_number().and_then(num_to_i64),
                ) {
                    (Some(p), Some(q)) => (p, q),
                    _ => return c.one(),
                }
            }
            _ => return c.one(),
        };
        num = g(num, p);
        den = den / g(den, q) * q;
    }
    rat(c, num, den)
}

struct Equivalence {
    i0: Expr,
    k: Expr,
    sing_point: Vec<Expr>,
}

/// `equivalence_hypergeometric(A, B, func)`.
fn equivalence_hypergeometric(
    c: &Context,
    a: &Expr,
    b: &Expr,
    func: &Expr,
) -> Result<Option<Equivalence>> {
    let x = &func.args()[0];
    let i1 = factor(
        c,
        &cancel(
            c,
            &add(
                c,
                vec![
                    div(c, &diff(c, a, x)?, &int(c, 2)),
                    div(c, &powi(c, a, 2), &int(c, 4)),
                    neg(c, b),
                ],
            ),
        )?,
    )?;
    let j1 = factor(
        c,
        &cancel(c, &a2(c, &m2(c, &powi(c, x, 2), &i1), &rat(c, 1, 4)))?,
    )?;
    let (num, dem) = numer_denom(c, &j1);
    let num = c.powdenest(&expand(c, &num)?);
    let dem = c.powdenest(&expand(c, &dem)?);
    let mut pows = vec![];
    power_counting(c, std::slice::from_ref(&num), x, &mut pows);
    let mut pd = vec![];
    power_counting(c, std::slice::from_ref(&dem), x, &mut pd);
    for p in pd {
        if !pows.contains(&p) {
            pows.push(p);
        }
    }
    let k = gcd_numbers(c, &pows);
    let inner = factor(
        c,
        &div(
            c,
            &sub(c, &div(c, &j1, &powi(c, &k, 2)), &rat(c, 1, 4)),
            &powi(c, &pow(c, x, &k), 2),
        ),
    )?;
    let i0 = c.powdenest_f(&simplify(c, &inner)?)?;
    let i0 = factor(
        c,
        &cancel(
            c,
            &c.powdenest_f(&subs(c, &i0, x, &pow(c, x, &div(c, &c.one(), &k)))?)?,
        )?,
    )?;
    if c.is_expr_kind(&i0, std::slice::from_ref(x), ExprKind::RationalFunction) != Some(true) {
        return Ok(None);
    }
    let (num, dem) = numer_denom(c, &i0);
    let mut np = vec![];
    power_counting(c, std::slice::from_ref(&num), x, &mut np);
    let max_num_pow = np
        .iter()
        .filter_map(|e| e.as_number().map(|n| n.to_f64()))
        .fold(f64::NEG_INFINITY, f64::max);
    let mut sing_point = vec![];
    let mut dem_pow: Vec<Expr> = vec![];
    for arg in args(&dem) {
        if has(&arg, x) {
            let (base, e) = base_exp(c, &arg);
            let target = if is_pow(&arg) { base } else { arg.clone() };
            dem_pow.push(e);
            let poly = c.poly_new(&target, std::slice::from_ref(x), None)?;
            let raw = c.roots_poly(&poly, RootsOpts::default(), true)?;
            let rs = c.roots_merge(raw);
            let Some((r0, _)) = rs.first() else {
                return Err(crate::Error::Index("list index out of range".into()));
            };
            sing_point.push(r0.clone());
        }
    }
    let mut dp: Vec<i64> = vec![];
    for e in &dem_pow {
        match e.as_number().and_then(num_to_i64) {
            Some(v) => dp.push(v),
            None => return Ok(None),
        }
    }
    dp.sort_unstable();
    if equivalence(max_num_pow, &dp) {
        return Ok(Some(Equivalence { i0, k, sing_point }));
    }
    Ok(None)
}

/// `equivalence(max_num_pow, dem_pow) == '2F1'`.
fn equivalence(max_num_pow: f64, dem_pow: &[i64]) -> bool {
    let is = |opts: &[&[i64]]| opts.contains(&dem_pow);
    if max_num_pow == 2.0 {
        is(&[&[2, 2], &[2, 2, 2]])
    } else if max_num_pow == 1.0 {
        is(&[&[1, 2, 2], &[2, 2, 2], &[1, 2], &[2, 2]])
    } else if max_num_pow == 0.0 {
        is(&[
            &[1, 1, 2],
            &[2, 2],
            &[1, 2, 2],
            &[1, 1],
            &[2],
            &[1, 2],
            &[2, 2],
        ])
    } else {
        false
    }
}

/// `match_2nd_2F1_hypergeometric(I, k, sing_point, func)`.
fn match_2f1(
    c: &Context,
    i: &Expr,
    k: &Expr,
    sing_point: &[Expr],
    func: &Expr,
) -> Result<Option<(Expr, Expr, Expr, Expr)>> {
    let x = &func.args()[0];
    let wa = wild(c, "a", &[])?;
    let wb = wild(c, "b", &[])?;
    let wc = wild(c, "c", &[])?;
    let ws = wild(c, "s", &[])?;
    let wr = wild(c, "r", &[])?;
    let alpha = wild(c, "alpha", &[])?;
    let beta = wild(c, "beta", &[])?;
    let gamma = wild(c, "gamma", &[])?;
    let delta = wild(c, "delta", &[])?;
    let one = c.one();
    let x2 = powi(c, x, 2);
    let i0 = div(
        c,
        &add(
            c,
            vec![
                mul(
                    c,
                    vec![
                        add(c, vec![wa.clone(), neg(c, &wb), one.clone()]),
                        add(c, vec![wa.clone(), neg(c, &wb), int(c, -1)]),
                        x2.clone(),
                    ],
                ),
                mul(
                    c,
                    vec![
                        int(c, 2),
                        a2(
                            c,
                            &m2(c, &add(c, vec![one.clone(), neg(c, &wa), neg(c, &wb)]), &wc),
                            &mul(c, vec![int(c, 2), wa.clone(), wb.clone()]),
                        ),
                        x.clone(),
                    ],
                ),
                m2(c, &wc, &sub(c, &wc, &int(c, 2))),
            ],
        ),
        &mul(c, vec![int(c, 4), x2.clone(), powi(c, &sub(c, x, &one), 2)]),
    );
    let (mob, t) = if sing_point.len() != 2 || !sing_point[0].is_zero() || !sing_point[1].is_one() {
        let sp = |n: usize| sing_point.get(n).cloned();
        let s0 = sp(0).ok_or_else(|| crate::Error::Index("list index out of range".into()))?;
        let s1 = sp(1).ok_or_else(|| crate::Error::Index("list index out of range".into()))?;
        let bb = m2(c, &neg(c, &alpha), &s0);
        let dd = m2(c, &neg(c, &gamma), &s1);
        let mut gg = alpha.clone();
        if sing_point.len() == 3 {
            let s2 = sing_point[2].clone();
            gg = div(c, &a2(c, &bb, &m2(c, &s2, &alpha)), &sub(c, &s2, &s1));
        }
        let mob = div(
            c,
            &a2(c, &m2(c, &alpha, x), &beta),
            &a2(c, &m2(c, &gamma, x), &delta),
        );
        let mob = subs(c, &mob, &beta, &bb)?;
        let mob = subs(c, &mob, &delta, &dd)?;
        let mob = subs(c, &mob, &gamma, &gg)?;
        let mob = cancel(c, &mob)?;
        let t = div(
            c,
            &sub(c, &beta, &m2(c, &delta, x)),
            &sub(c, &m2(c, &gamma, x), &alpha),
        );
        let t = subs(
            c,
            &subs(c, &subs(c, &t, &beta, &bb)?, &delta, &dd)?,
            &gamma,
            &gg,
        )?;
        (mob, cancel(c, &t)?)
    } else {
        (x.clone(), x.clone())
    };
    let i = subs(c, i, x, &t)?;
    let i = m2(c, &i, &powi(c, &diff(c, &t, x)?, 2));
    let i = factor(c, &i)?;
    let (_, i0_dem) = numer_denom(c, &i0);
    let mut dict_i: Vec<(Expr, Expr)> = vec![
        (x2.clone(), c.zero()),
        (x.clone(), c.zero()),
        (one.clone(), c.zero()),
    ];
    let pairs = collect_dict(
        c,
        &expand(c, &cancel(c, &m2(c, &i, &i0_dem))?)?,
        &[x2.clone(), x.clone()],
    )?;
    for (k_, v) in pairs {
        match dict_i.iter_mut().find(|(kk, _)| *kk == k_) {
            Some(e) => e.1 = v,
            None => dict_i.push((k_, v)),
        }
    }
    let lhs_of = |key: &Expr| dict_i.iter().find(|(k_, _)| k_ == key).unwrap().1.clone();
    let (l0, l1, l2) = (lhs_of(&x2), lhs_of(x), lhs_of(&one));
    let mut cc = sub(c, &one, &factor(c, &sqrt(c, &a2(c, &one, &l2)))?);
    if !has_where(&cc, is_symbol) {
        // min(roots(Eq(l2, c*(c - 2)), c))
        let cpoly = sub(c, &l2, &m2(c, &wc, &sub(c, &wc, &int(c, 2))));
        let poly = c.poly_new(&cpoly, std::slice::from_ref(&wc), None)?;
        let rs = c.roots_merge(c.roots_poly(&poly, RootsOpts::default(), true)?);
        let mut best: Option<Expr> = None;
        for (r, _) in rs {
            best = Some(match best {
                None => r,
                Some(b) => {
                    if facts(&sub(c, &r, &b)).negative() == Some(true) {
                        r
                    } else {
                        b
                    }
                }
            });
        }
        if let Some(b) = best {
            cc = b;
        }
    }
    let s = factor(c, &sqrt(c, &a2(c, &l0, &one)))?;
    let r = sub(
        c,
        &cc,
        &factor(
            c,
            &sqrt(
                c,
                &add(
                    c,
                    vec![powi(c, &cc, 2), powi(c, &s, 2), l1, m2(c, &int(c, -2), &cc)],
                ),
            ),
        )?,
    );
    let a = div(c, &a2(c, &r, &s), &int(c, 2));
    let b = div(c, &sub(c, &r, &s), &int(c, 2));
    let _ = (ws, wr, k);
    Ok(Some((
        simplify(c, &a)?,
        simplify(c, &b)?,
        simplify(c, &cc)?,
        mob,
    )))
}

pub fn hypergeometric_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    let eq = p.eq_preprocessed()?;
    let func = &p.func;
    let Some((a, b)) = match_2nd_hypergeometric(c, &eq, func)? else {
        return Ok(None);
    };
    let Some(d) = equivalence_hypergeometric(c, &a, &b, func)? else {
        return Ok(None);
    };
    let Some((ha, hb, hc, mob)) = match_2f1(c, &d.i0, &d.k, &d.sing_point, func)? else {
        return Ok(None);
    };
    Ok(Some(Matched::Hypergeometric(Match2F1 {
        a: ha,
        b: hb,
        c: hc,
        k: d.k,
        mobius: mob,
        big_a: a,
        big_b: b,
    })))
}

/// `get_sol_2F1_hypergeometric(eq, func, match_object)`.
pub fn hypergeometric_solution(p: &OdeProblem, m: &Matched) -> Result<Vec<Expr>> {
    let c = &p.c;
    let Matched::Hypergeometric(mo) = m else {
        unreachable!()
    };
    let func = &p.func;
    let x = &p.sym;
    let cs = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(&p.eq)),
        2,
    );
    let (c0, c1) = (&cs[0], &cs[1]);
    let (a, b, cc) = (&mo.a, &mo.b, &mo.c);
    let one = c.one();
    let hyp = |ap: Vec<Expr>, bq: Vec<Expr>, z: &Expr| c.hyper_new(&ap, &bq, z, true);
    let mut sol: Option<Expr> = None;
    if facts(cc).integer() == Some(false) {
        let h1 = hyp(vec![a.clone(), b.clone()], vec![cc.clone()], x)?;
        let h2 = hyp(
            vec![a2(c, &sub(c, a, cc), &one), a2(c, &sub(c, b, cc), &one)],
            vec![sub(c, &int(c, 2), cc)],
            x,
        )?;
        sol = Some(a2(
            c,
            &m2(c, c0, &h1),
            &mul(c, vec![c1.clone(), h2, pow(c, x, &sub(c, &one, cc))]),
        ));
    } else if cc.is_one() {
        let h = hyp(vec![a.clone(), b.clone()], vec![cc.clone()], x)?;
        let inner = div(
            c,
            &a2(
                c,
                &m2(
                    c,
                    &neg(c, &add(c, vec![a.clone(), b.clone(), one.clone()])),
                    x,
                ),
                cc,
            ),
            &sub(c, &powi(c, x, 2), x),
        );
        let num = exp(c, &integral(c, &inner, x)?)?;
        let y2 = m2(
            c,
            &integral(c, &div(c, &num, &powi(c, &c.hyperexpand(&h)?, 2)), x)?,
            &h,
        );
        sol = Some(a2(c, &m2(c, c0, &h), &m2(c, c1, &y2)));
    } else if facts(&sub(c, &sub(c, cc, a), b)).integer() == Some(false) {
        let omx = sub(c, &one, x);
        let h1 = hyp(
            vec![a.clone(), b.clone()],
            vec![sub(c, &add(c, vec![one.clone(), a.clone(), b.clone()]), cc)],
            &omx,
        )?;
        let cab = sub(c, &sub(c, cc, a), b);
        let h2 = hyp(
            vec![sub(c, cc, a), sub(c, cc, b)],
            vec![a2(c, &one, &cab)],
            &omx,
        )?;
        sol = Some(a2(
            c,
            &m2(c, c0, &h1),
            &mul(c, vec![c1.clone(), h2, pow(c, &omx, &cab)]),
        ));
    }
    let Some(mut sol) = sol else {
        return not_impl(format!(
            "The given ODE {} cannot be solved by the hypergeometric method",
            sstr(&p.eq)
        ));
    };
    let mob = &mo.mobius;
    let dtdx = simplify(c, &div(c, &one, &diff(c, mob, x)?))?;
    let bb = m2(
        c,
        &subs(
            c,
            &sub(
                c,
                &m2(c, &add(c, vec![a.clone(), b.clone(), one.clone()]), x),
                cc,
            ),
            x,
            mob,
        )?,
        &dtdx,
    );
    let x2x = sub(c, &powi(c, x, 2), x);
    let bb = factor(
        c,
        &a2(
            c,
            &bb,
            &m2(
                c,
                &subs(c, &x2x, x, mob)?,
                &m2(c, &diff(c, &dtdx, x)?, &dtdx),
            ),
        ),
    )?;
    let aa = factor(c, &m2(c, &subs(c, &x2x, x, mob)?, &powi(c, &dtdx, 2)))?;
    let e = exp(
        c,
        &c.logcombine(
            &integral(c, &cancel(c, &div(c, &bb, &m2(c, &int(c, 2), &aa)))?, x)?,
            true,
        ),
    )?;
    sol = subs(c, &sol, x, mob)?;
    let xk = pow(c, x, &mo.k);
    sol = subs(c, &sol, x, &xk)?;
    let e = subs(c, &e, x, &xk)?;
    let kexp = div(c, &a2(c, &neg(c, &mo.k), &one), &int(c, 2));
    if facts(&mo.big_a).zero() != Some(true) {
        let e1 = integral(c, &div(c, &mo.big_a, &int(c, 2)), x)?;
        let e1 = exp(c, &c.logcombine(&e1, true))?;
        let s = m2(
            c,
            &cancel(c, &mul(c, vec![e, powi(c, &e1, -1), pow(c, x, &kexp)]))?,
            &sol,
        );
        return Ok(vec![eq(c, func, &s)?]);
    }
    let s = m2(c, &cancel(c, &m2(c, &e, &pow(c, x, &kexp)))?, &sol);
    Ok(vec![eq(c, func, &s)?])
}
