use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `get_numbered_constants(eq, num)`.
pub(super) fn constants(c: &Context, eqs: &[Expr], n: usize) -> Vec<Expr> {
    numbered_symbols(c, "C", 1, &constant_exclusions(c, eqs), n)
}

pub(super) fn dsolve_rhs(c: &Context, eq_: &Expr, hint: &str) -> Result<Expr> {
    let opts = OdeOpts {
        hint: hint.to_string(),
        n: Some(6),
        ..OdeOpts::default()
    };
    match dsolve(c, eq_, None, true, &opts)? {
        DsolveOut::Sols(s) if !s.is_empty() => Ok(rhs(&s[0])),
        _ => Err(Error::Index("list index out of range".into())),
    }
}

/// `dsolve`'s fallback for a system `dsolve_system` can't solve:
/// `(as_set, solutions)`.
pub fn dsolve_legacy(
    c: &Context,
    eqs: &[Expr],
    funcs: Option<&[Expr]>,
    ics: &[(Expr, Expr)],
) -> Result<(bool, Vec<Expr>)> {
    let mut mt = classify_sysode_match(c, eqs, funcs)?;
    let t = first_t(c, &mt.eq[0])?;
    let flat: Vec<Expr> = mt.func.iter().flatten().cloned().collect();
    for i in 0..mt.eq.len() {
        for fe in mt.func.clone() {
            if fe.len() > 1 {
                continue;
            }
            let fi = mt.func.get(i).and_then(|f| f.first()).cloned();
            let Some(fi) = fi else { continue };
            let o = ode_order(&mt.eq[i], &fi);
            let co = coeff(c, &mt.eq[i], &diffn(c, &fi, &t, o)?);
            if crate::assume::facts(&co).negative() == Some(true) {
                mt.eq[i] = neg(c, &mt.eq[i]);
            }
        }
    }
    let orders: Vec<usize> = mt.order.iter().map(|(_, o)| *o).collect();
    if !orders.iter().all(|o| *o == orders[0]) {
        return value_err("It solves only those systems of equations whose orders are equal");
    }
    if flat.len() != mt.eq.len() {
        return value_err(
            "dsolve() and classify_sysode() work with number of functions being equal to number of equations",
        );
    }
    let Some(ty) = mt.type_of_equation.clone() else {
        return not_impl("");
    };
    let order = orders[0];
    let n = mt.no_of_equation;
    let (is_set, sols) = if mt.is_linear {
        if n == 2 && order == 1 {
            (false, sysode_linear_2eq_order1(c, &mut mt)?)
        } else {
            return Err(Error::Key(format!("sysode_linear_{n}eq_order{order}")));
        }
    } else if n == 2 && order == 1 {
        nonlinear_2eq::sysode_nonlinear_2eq_order1(c, &mut mt, &ty)?
    } else if n == 3 && order == 1 {
        (
            false,
            nonlinear_3eq::sysode_nonlinear_3eq_order1(c, &mt, &ty)?,
        )
    } else {
        return Err(Error::Key(format!("sysode_nonlinear_{n}eq_order{order}")));
    };
    if !ics.is_empty() {
        let tf = free(c, &tuple(c, sols.clone()));
        let ef = free(c, &tuple(c, mt.eq.clone()));
        let mut cons: Vec<Expr> = tf.into_iter().filter(|s| !ef.contains(s)).collect();
        crate::order::ordered(&mut cons);
        let solved = solve_ics(c, &sols, &flat, &cons, ics)?;
        let out = sols
            .iter()
            .map(|s| subs_dict(c, s, &solved))
            .collect::<Result<_>>()?;
        return Ok((false, out));
    }
    Ok((is_set, sols))
}

mod nonlinear_2eq {
    use super::super::*;

    /// `sysode_nonlinear_2eq_order1(match_)`: `(as_set, solutions)`.
    pub fn sysode_nonlinear_2eq_order1(
        c: &Context,
        mt: &mut SysMatch,
        ty: &str,
    ) -> Result<(bool, Vec<Expr>)> {
        let t = first_t(c, &mt.eq[0])?;
        if ty == "type5" {
            return Ok((true, type5(c, &mt.func, &t, &mt.eq)?));
        }
        let xt = mt.func[0][0].clone();
        let yt = mt.func[1][0].clone();
        for i in 0..2 {
            let co = fc(&mt.func_coeff, i, &mt.func[i][0], 1)?;
            let mut eqs = c.zero();
            for term in add_args(c, &mt.eq[i]) {
                eqs = a2(c, &eqs, &div(c, &term, &co));
            }
            mt.eq[i] = eqs;
        }
        let eq_ = mt.eq.clone();
        match ty {
            "type1" => Ok((false, type1_2(c, &xt, &yt, &t, &eq_, false)?)),
            "type2" => Ok((false, type1_2(c, &xt, &yt, &t, &eq_, true)?)),
            "type3" => Ok((false, type3(c, &xt, &yt, &t, &eq_)?)),
            "type4" => Ok((true, type4(c, &xt, &yt, &t, &eq_)?)),
            _ => Err(Error::Type("cannot access local variable 'sol'".into())),
        }
    }

    /// Types 1 (`x' = x**n*f`) and 2 (`x' = exp(n*x)*f`).
    fn type1_2(
        c: &Context,
        xt: &Expr,
        yt: &Expr,
        t: &Expr,
        eq_: &[Expr],
        expo: bool,
    ) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let n = wild(c, "n", &[xt.clone(), yt.clone()])?;
        let f = wild(c, "f", &[])?;
        let u = symbol(c, "u");
        let v = symbol(c, "v");
        let dx = diff(c, xt, t)?;
        let pat = if expo {
            sub(c, &dx, &m2(c, &exp(c, &m2(c, &n, xt))?, &f))
        } else {
            sub(c, &dx, &m2(c, &pow(c, xt, &n), &f))
        };
        let r = mtch(c, &eq_[0], &pat)?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let rf = get0(c, &r, &f);
        let g = subs(c, &div(c, &sub(c, &diff(c, yt, t)?, &eq_[1]), &rf), yt, &v)?;
        let ff = subs(c, &subs(c, &rf, xt, &u)?, yt, &v)?;
        let nn = get0(c, &r, &n);
        let ig = integral(c, &div(c, &c.one(), &g), &v)?;
        let phi = if expo {
            if !nn.is_zero() {
                m2(
                    c,
                    &div(c, &int(c, -1), &nn),
                    &log(c, &sub(c, c1, &m2(c, &nn, &ig)))?,
                )
            } else {
                a2(c, c1, &ig)
            }
        } else if !nn.is_one() {
            let one_n = sub(c, &c.one(), &nn);
            pow(
                c,
                &a2(c, c1, &m2(c, &one_n, &ig)),
                &div(c, &c.one(), &one_n),
            )
        } else {
            m2(c, c1, &exp(c, &ig)?)
        };
        let phi = doit(c, &phi)?;
        let inner = doit(
            c,
            &integral(
                c,
                &div(c, &c.one(), &m2(c, &g, &subs(c, &ff, &u, &phi)?)),
                &v,
            )?,
        )?;
        let sol2 = solve_list(
            c,
            &sub(c, &sub(c, &inner, t), c2),
            &v,
            SolveFlags::default(),
        )?;
        let mut sol = vec![];
        for s in sol2 {
            sol.push(eq(c, xt, &subs(c, &phi, &v, &s)?)?);
            sol.push(eq(c, yt, &s)?);
        }
        Ok(sol)
    }

    fn type3(c: &Context, xt: &Expr, yt: &Expr, t: &Expr, eq_: &[Expr]) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 4);
        let c2 = &cs[1];
        let vh = FunctionHead::undefined("v", &[])?;
        let u = symbol(c, "u");
        let vu = apply(c, &vh, std::slice::from_ref(&u))?;
        let f = wild(c, "f", &[])?;
        let g = wild(c, "g", &[])?;
        let r1 = mtch(c, &eq_[0], &sub(c, &diff(c, xt, t)?, &f))?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let r2 = mtch(c, &eq_[1], &sub(c, &diff(c, yt, t)?, &g))?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let ff = subs(c, &subs(c, &get0(c, &r1, &f), xt, &u)?, yt, &vu)?;
        let gg = subs(c, &subs(c, &get0(c, &r2, &g), xt, &u)?, yt, &vu)?;
        let deq = eq(c, &diff(c, &vu, &u)?, &div(c, &gg, &ff))?;
        let sol2r = match dsolve(
            c,
            &deq,
            None,
            true,
            &OdeOpts {
                n: Some(6),
                ..OdeOpts::default()
            },
        )? {
            DsolveOut::Sols(s) => s,
            DsolveOut::All(_) => vec![],
        };
        let mut sol1 = vec![];
        let mut last = None;
        for s2 in &sol2r {
            let integ = doit(
                c,
                &integral(c, &div(c, &c.one(), &subs(c, &ff, &vu, &rhs(s2))?), &u)?,
            )?;
            sol1 = solve_list(
                c,
                &sub(c, &sub(c, &integ, t), c2),
                &u,
                SolveFlags::default(),
            )?;
            last = Some(s2.clone());
        }
        let Some(s2) = last else {
            return Err(Error::Type("cannot access local variable 'sol1'".into()));
        };
        let mut sol = vec![];
        for s in sol1 {
            sol.push(eq(c, xt, &s)?);
            sol.push(eq(c, yt, &subs(c, &rhs(&s2), &u, &s)?)?);
        }
        Ok(sol)
    }

    fn type4(c: &Context, xt: &Expr, yt: &Expr, t: &Expr, eq_: &[Expr]) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let c1 = &cs[0];
        let u = symbol(c, "u");
        let v = symbol(c, "v");
        let uh = FunctionHead::undefined("U", &[])?;
        let vh = FunctionHead::undefined("V", &[])?;
        let f = wild(c, "f", &[])?;
        let g = wild(c, "g", &[])?;
        let f1 = wild(c, "f1", &[v.clone(), t.clone()])?;
        let f2 = wild(c, "f2", &[v.clone(), t.clone()])?;
        let g1 = wild(c, "g1", &[u.clone(), t.clone()])?;
        let g2 = wild(c, "g2", &[u.clone(), t.clone()])?;
        let r1 = mtch(c, &eq_[0], &sub(c, &diff(c, xt, t)?, &f))?.unwrap();
        let r2 = mtch(c, &eq_[1], &sub(c, &diff(c, yt, t)?, &g))?.unwrap();
        let reps = [(xt.clone(), u.clone()), (yt.clone(), v.clone())];
        let fs = subs_seq(c, &get0(c, &r1, &f), &reps)?;
        let gs = subs_seq(c, &get0(c, &r2, &g), &reps)?;
        let (num, den) = numer_denom(c, &div(c, &fs, &gs));
        let rr1 = mtch(c, &num, &m2(c, &f1, &g1))?.unwrap();
        let rr2 = mtch(c, &den, &m2(c, &f2, &g2))?.unwrap();
        let phi = div(c, &fs, &num);
        let (ff1, ff2) = (get0(c, &rr1, &f1), get0(c, &rr2, &f2));
        let (gg1, gg2) = (get0(c, &rr1, &g1), get0(c, &rr2, &g2));
        let base = add(
            c,
            vec![
                doit(c, &integral(c, &div(c, &ff2, &ff1), &u)?)?,
                neg(c, &doit(c, &integral(c, &div(c, &gg1, &gg2), &v)?)?),
                neg(c, c1),
            ],
        );
        let sol1r = solve_list(c, &base, &u, SolveFlags::default())?;
        let sol2r = solve_list(c, &base, &v, SolveFlags::default())?;
        let vt = apply(c, &vh, std::slice::from_ref(t))?;
        let ut = apply(c, &uh, std::slice::from_ref(t))?;
        let mut sol = vec![];
        for s in sol1r {
            let e = sub(
                c,
                &diff(c, &vt, t)?,
                &mul(
                    c,
                    vec![
                        subs(c, &subs(c, &ff2, &u, &s)?, &v, &vt)?,
                        subs(c, &gg2, &v, &vt)?,
                        subs(c, &subs(c, &phi, &u, &s)?, &v, &vt)?,
                    ],
                ),
            );
            sol.push(eq(c, yt, &dsolve_rhs(c, &e, "default")?)?);
        }
        for s in sol2r {
            let e = sub(
                c,
                &diff(c, &ut, t)?,
                &mul(
                    c,
                    vec![
                        subs(c, &ff1, &u, &ut)?,
                        subs(c, &subs(c, &gg1, &v, &s)?, &u, &ut)?,
                        subs(c, &subs(c, &phi, &v, &s)?, &u, &ut)?,
                    ],
                ),
            );
            sol.push(eq(c, xt, &dsolve_rhs(c, &e, "default")?)?);
        }
        let mut uniq: Vec<Expr> = vec![];
        for s in sol {
            if !uniq.contains(&s) {
                uniq.push(s);
            }
        }
        Ok(uniq)
    }

    fn type5(c: &Context, func: &[FuncEntry], t: &Expr, eq_: &[Expr]) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let f = wild(c, "f", &[])?;
        let g = wild(c, "g", &[])?;
        let mut found = None;
        for fe in func {
            if fe.len() > 1 {
                let fx = head(&func[0][0]).unwrap();
                let fy = head(&func[0][1]).unwrap();
                let mut r = check_type5(c, eq_, t, &fx, &fy)?;
                let (mut x, mut y) = (fx.clone(), fy.clone());
                if r.is_none() {
                    r = check_type5(c, eq_, t, &fy, &fx)?;
                    std::mem::swap(&mut x, &mut y);
                }
                found = Some((x, y, r));
            }
        }
        let _ = (f, g);
        let Some((x, y, Some((rf, rg)))) = found else {
            return Err(Error::Type("'NoneType' object is not subscriptable".into()));
        };
        let xt = apply(c, &x, std::slice::from_ref(t))?;
        let yt = apply(c, &y, std::slice::from_ref(t))?;
        let x1 = diff(c, &xt, t)?;
        let y1 = diff(c, &yt, t)?;
        let s1 = a2(
            c,
            &m2(c, c1, t),
            &subs(c, &subs(c, &rf, &x1, c1)?, &y1, c2)?,
        );
        let s2 = a2(
            c,
            &m2(c, c2, t),
            &subs(c, &subs(c, &rg, &x1, c1)?, &y1, c2)?,
        );
        Ok(vec![eq(c, &xt, &s1)?, eq(c, &yt, &s2)?])
    }
}

mod nonlinear_3eq {
    use super::super::*;
    #[allow(unused_imports)]
    use bela_polytools::prelude::*;
    #[allow(unused_imports)]
    use bela_simplify::prelude::*;

    pub fn sysode_nonlinear_3eq_order1(c: &Context, mt: &SysMatch, ty: &str) -> Result<Vec<Expr>> {
        let xt = mt.func[0][0].clone();
        let yt = mt.func[1][0].clone();
        let zt = mt.func[2][0].clone();
        let t = first_t(c, &mt.eq[0])?;
        match ty {
            "type1" | "type2" => type1_2(c, &xt, &yt, &zt, &t, &mt.eq, ty == "type2"),
            _ => not_impl(format!("sysode_nonlinear_3eq_order1 {ty}")),
        }
    }

    fn lcm_numbers(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        let (fa, fb) = (a.clone(), b.clone());
        let polys = match c.parallel_poly_from_expr(&[fa.clone(), fb.clone()], &[])? {
            Ok(p) => p,
            Err(_) => {
                // numbers: lcm of integers
                let (ia, ib) = (
                    a.as_number().and_then(num_to_i64),
                    b.as_number().and_then(num_to_i64),
                );
                if let (Some(x), Some(y)) = (ia, ib) {
                    fn g(a: i64, b: i64) -> i64 {
                        if b == 0 { a.abs() } else { g(b, a % b) }
                    }
                    let gg = g(x, y);
                    return Ok(int(c, if gg == 0 { 0 } else { (x / gg * y).abs() }));
                }
                return Ok(m2(c, &fa, &fb));
            }
        };
        let l = c.poly_lcm2(&polys[0], &polys[1])?;
        Ok(c.poly_as_expr(&l))
    }

    fn type1_2(
        c: &Context,
        xt: &Expr,
        yt: &Expr,
        zt: &Expr,
        t: &Expr,
        eq_: &[Expr],
        two: bool,
    ) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let (u, v, w) = (symbol(c, "u"), symbol(c, "v"), symbol(c, "w"));
        let ex = [xt.clone(), yt.clone(), zt.clone(), t.clone()];
        let p = wild(c, "p", &ex)?;
        let q = wild(c, "q", &ex)?;
        let s = wild(c, "s", &ex)?;
        let f = wild(c, "f", &[])?;
        let dx = diff(c, xt, t)?;
        let dy = diff(c, yt, t)?;
        let dz = diff(c, zt, t)?;
        let none = || Error::Type("'NoneType' object is not subscriptable".into());
        let (rp, rq, rs, rf) = if !two {
            let r = mtch(
                c,
                &sub(c, &dx, &eq_[0]),
                &mul(c, vec![p.clone(), yt.clone(), zt.clone()]),
            )?
            .ok_or_else(none)?;
            let r2 = mtch(
                c,
                &sub(c, &dy, &eq_[1]),
                &mul(c, vec![q.clone(), zt.clone(), xt.clone()]),
            )?
            .ok_or_else(none)?;
            let r3 = mtch(
                c,
                &sub(c, &dz, &eq_[2]),
                &mul(c, vec![s.clone(), xt.clone(), yt.clone()]),
            )?
            .ok_or_else(none)?;
            (get0(c, &r, &p), get0(c, &r2, &q), get0(c, &r3, &s), c.one())
        } else {
            let r1 = mtch(
                c,
                &sub(c, &dx, &eq_[0]),
                &mul(c, vec![yt.clone(), zt.clone(), f.clone()]),
            )?
            .ok_or_else(none)?;
            let r = mtch(
                c,
                &c.collect_const(&get0(c, &r1, &f), &[], true)?,
                &m2(c, &p, &f),
            )?
            .ok_or_else(none)?;
            let rf = get0(c, &r, &f);
            let r2 = mtch(
                c,
                &div(c, &sub(c, &dy, &eq_[1]), &rf),
                &mul(c, vec![q.clone(), zt.clone(), xt.clone()]),
            )?
            .ok_or_else(none)?;
            let r3 = mtch(
                c,
                &div(c, &sub(c, &dz, &eq_[2]), &rf),
                &mul(c, vec![s.clone(), xt.clone(), yt.clone()]),
            )?
            .ok_or_else(none)?;
            (get0(c, &r, &p), get0(c, &r2, &q), get0(c, &r3, &s), rf)
        };
        let (n1, d1) = numer_denom(c, &rp);
        let (n2, d2) = numer_denom(c, &rq);
        let (n3, d3) = numer_denom(c, &rs);
        let eqs = if !two {
            vec![
                add(
                    c,
                    vec![m2(c, &n1, &u), neg(c, &m2(c, &d1, &v)), m2(c, &d1, &w)],
                ),
                add(
                    c,
                    vec![m2(c, &d2, &u), m2(c, &n2, &v), neg(c, &m2(c, &d2, &w))],
                ),
                add(
                    c,
                    vec![
                        m2(c, &d3, &u),
                        neg(c, &m2(c, &d3, &v)),
                        neg(c, &m2(c, &n3, &w)),
                    ],
                ),
            ]
        } else {
            vec![
                add(
                    c,
                    vec![m2(c, &n1, &u), neg(c, &m2(c, &d1, &v)), m2(c, &d1, &w)],
                ),
                add(
                    c,
                    vec![m2(c, &d2, &u), m2(c, &n2, &v), neg(c, &m2(c, &d2, &w))],
                ),
                add(
                    c,
                    vec![neg(c, &m2(c, &d3, &u)), m2(c, &d3, &v), m2(c, &n3, &w)],
                ),
            ]
        };
        let val = match c.solve(
            eqs,
            false,
            vec![u.clone(), v.clone()],
            true,
            SolveFlags::default(),
        )? {
            SolveOutput::Dict(d) => d,
            SolveOutput::Dicts(mut d) if !d.is_empty() => d.remove(0),
            _ => return Err(Error::Key("v".into())),
        };
        let look = |k: &Expr| {
            val.iter()
                .find(|(a, _)| a == k)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(sstr(k)))
        };
        let vals = [look(&v)?, look(&u)?];
        let cc = lcm_numbers(c, &numer_denom(c, &vals[0]).1, &numer_denom(c, &vals[1]).1)?;
        let (a, b) = if !two {
            (subs(c, &vals[1], &w, &cc)?, subs(c, &vals[0], &w, &cc)?)
        } else {
            (subs(c, &vals[0], &w, &cc)?, subs(c, &vals[1], &w, &cc)?)
        };
        let sq = |num: Expr, den: Expr| sqrt(c, &div(c, &num, &den));
        let xx = |e: &Expr| powi(c, e, 2);
        let y_x = sq(
            add(
                c,
                vec![
                    m2(c, &cc, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![a.clone(), sub(c, &cc, &a), xx(xt)])),
                ],
            ),
            m2(c, &b, &sub(c, &cc, &b)),
        );
        let z_x = sq(
            add(
                c,
                vec![
                    m2(c, &b, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![a.clone(), sub(c, &b, &a), xx(xt)])),
                ],
            ),
            m2(c, &cc, &sub(c, &b, &cc)),
        );
        let z_y = sq(
            add(
                c,
                vec![
                    m2(c, &a, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![b.clone(), sub(c, &a, &b), xx(yt)])),
                ],
            ),
            m2(c, &cc, &sub(c, &a, &cc)),
        );
        let x_y = sq(
            add(
                c,
                vec![
                    m2(c, &cc, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![b.clone(), sub(c, &cc, &b), xx(yt)])),
                ],
            ),
            m2(c, &a, &sub(c, &cc, &a)),
        );
        let x_z = sq(
            add(
                c,
                vec![
                    m2(c, &b, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![cc.clone(), sub(c, &b, &cc), xx(zt)])),
                ],
            ),
            m2(c, &a, &sub(c, &b, &a)),
        );
        let y_z = sq(
            add(
                c,
                vec![
                    m2(c, &a, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![cc.clone(), sub(c, &a, &cc), xx(zt)])),
                ],
            ),
            m2(c, &b, &sub(c, &a, &b)),
        );
        let ds = |e: Expr| -> Result<Expr> {
            match dsolve(
                c,
                &e,
                None,
                true,
                &OdeOpts {
                    n: Some(6),
                    ..OdeOpts::default()
                },
            )? {
                DsolveOut::Sols(s) if s.len() == 1 => Ok(s[0].clone()),
                DsolveOut::Sols(s) => Ok(tuple(c, s)),
                DsolveOut::All(_) => unreachable!(),
            }
        };
        let sol1 = ds(sub(
            c,
            &m2(c, &a, &dx),
            &mul(c, vec![sub(c, &b, &cc), y_x, z_x, rf.clone()]),
        ))?;
        let sol2 = ds(sub(
            c,
            &m2(c, &b, &dy),
            &mul(c, vec![sub(c, &cc, &a), z_y, x_y, rf.clone()]),
        ))?;
        let sol3 = ds(sub(
            c,
            &m2(c, &cc, &dz),
            &mul(c, vec![sub(c, &a, &b), x_z, y_z, rf]),
        ))?;
        Ok(vec![sol1, sol2, sol3])
    }
}
