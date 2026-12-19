use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

fn match_get(c: &Context, r: &crate::build::matching::Repl, w: &Expr) -> Expr {
    get0(c, r, w)
}

/// `check_type` of `check_nonlinear_2eq_order1`, for `x`, `y` (heads).
pub(super) fn check_type5(
    c: &Context,
    eq: &[Expr],
    t: &Expr,
    x: &FunctionHead,
    y: &FunctionHead,
) -> Result<Option<(Expr, Expr)>> {
    let f = wild(c, "f", &[])?;
    let g = wild(c, "g", &[])?;
    let xt = apply(c, x, std::slice::from_ref(t))?;
    let yt = apply(c, y, std::slice::from_ref(t))?;
    let dx = diff(c, &xt, t)?;
    let dy = diff(c, &yt, t)?;
    let p1 = add(c, vec![m2(c, t, &dx), neg(c, &xt), f.clone()]);
    let p2 = add(c, vec![m2(c, t, &dy), neg(c, &yt), g.clone()]);
    let q1 = add(c, vec![dx.clone(), neg(c, &div(c, &xt, t)), div(c, &f, t)]);
    let q2 = add(c, vec![dy.clone(), neg(c, &div(c, &yt, t)), div(c, &g, t)]);
    let tries = [
        (eq[0].clone(), eq[1].clone(), &p1, &p2),
        (eq[0].clone(), eq[1].clone(), &q1, &q2),
        (neg(c, &eq[0]), neg(c, &eq[1]), &p1, &p2),
        (neg(c, &eq[0]), neg(c, &eq[1]), &q1, &q2),
    ];
    for (e0, e1, pa, pb) in tries {
        let r1 = mtch(c, &e0, pa)?;
        let r2 = mtch(c, &e1, pb)?;
        if let (Some(r1), Some(r2)) = (r1, r2) {
            if !r1.0.is_empty() && !r2.0.is_empty() {
                return Ok(Some((match_get(c, &r1, &f), match_get(c, &r2, &g))));
            }
        }
    }
    Ok(None)
}

fn uv_free(c: &Context, e: &Expr, t: &Expr, reps: &[(Expr, Expr)]) -> Result<bool> {
    Ok(!has(&subs_seq(c, e, reps)?, t))
}

/// `check_nonlinear_2eq_order1(eq, func, func_coef)` (normalizes `eq`).
pub(super) fn check_nonlinear_2eq_order1(
    c: &Context,
    eq: &mut [Expr],
    func: &[FuncEntry],
    m: &FuncCoeff,
) -> Result<Option<String>> {
    let t = first_t(c, &eq[0])?;
    let u = dummy(c, "u");
    let v = dummy(c, "v");
    if func.iter().any(|f| f.len() > 1) {
        let fx = head(&func[0][0]).unwrap();
        let fy = head(&func[0][1]).unwrap();
        let ok = |r: Option<(Expr, Expr)>| -> Result<bool> {
            let Some((rf, rg)) = r else { return Ok(false) };
            let xt = apply(c, &fx, std::slice::from_ref(&t))?;
            let yt = apply(c, &fy, std::slice::from_ref(&t))?;
            let reps = [
                (diff(c, &xt, &t)?, u.clone()),
                (diff(c, &yt, &t)?, v.clone()),
            ];
            Ok(uv_free(c, &rf, &t, &reps)? && uv_free(c, &rg, &t, &reps)?)
        };
        if ok(check_type5(c, eq, &t, &fx, &fy)?)? || ok(check_type5(c, eq, &t, &fy, &fx)?)? {
            return Ok(Some("type5".into()));
        }
        return Ok(None);
    }
    let xt = func[0][0].clone();
    let yt = func[1][0].clone();
    let n = wild(c, "n", &[xt.clone(), yt.clone()])?;
    let f = wild(c, "f", &[])?;
    let f1w = wild(c, "f1", &[v.clone(), t.clone()])?;
    let f2w = wild(c, "f2", &[v.clone(), t.clone()])?;
    let g1w = wild(c, "g1", &[u.clone(), t.clone()])?;
    let g2w = wild(c, "g2", &[u.clone(), t.clone()])?;
    for i in 0..2 {
        let co = fc(m, i, &func[i][0], 1)?;
        let mut eqs = c.zero();
        for term in add_args(c, &eq[i]) {
            eqs = a2(c, &eqs, &div(c, &term, &co));
        }
        eq[i] = eqs;
    }
    let dx = diff(c, &xt, &t)?;
    let dy = diff(c, &yt, &t)?;
    let xyuv = [(xt.clone(), u.clone()), (yt.clone(), v.clone())];
    // type1
    let r = mtch(c, &eq[0], &sub(c, &dx, &m2(c, &pow(c, &xt, &n), &f)))?;
    if let Some(r) = &r {
        let rf = match_get(c, r, &f);
        let g = div(c, &sub(c, &dy, &eq[1]), &rf);
        if !has(&g, &xt) && !has(&subs(c, &g, &yt, &v)?, &t) && uv_free(c, &rf, &t, &xyuv)? {
            return Ok(Some("type1".into()));
        }
    }
    let r = mtch(
        c,
        &eq[0],
        &sub(c, &dx, &m2(c, &exp(c, &m2(c, &n, &xt))?, &f)),
    )?;
    if let Some(r) = &r {
        let rf = match_get(c, r, &f);
        let g = div(c, &sub(c, &dy, &eq[1]), &rf);
        if !has(&g, &xt) && !has(&subs(c, &g, &yt, &v)?, &t) && uv_free(c, &rf, &t, &xyuv)? {
            return Ok(Some("type2".into()));
        }
    }
    let g = wild(c, "g", &[])?;
    let r1 = mtch(c, &eq[0], &sub(c, &dx, &f))?;
    let r2 = mtch(c, &eq[1], &sub(c, &dy, &g))?;
    if let (Some(r1), Some(r2)) = (&r1, &r2) {
        if uv_free(c, &match_get(c, r1, &f), &t, &xyuv)?
            && uv_free(c, &match_get(c, r2, &g), &t, &xyuv)?
        {
            return Ok(Some("type3".into()));
        }
    }
    let (Some(r1), Some(r2)) = (r1, r2) else {
        return Err(Error::Type("'NoneType' object is not subscriptable".into()));
    };
    let q = div(
        c,
        &subs_seq(c, &match_get(c, &r1, &f), &xyuv)?,
        &subs_seq(c, &match_get(c, &r2, &g), &xyuv)?,
    );
    let (num, den) = numer_denom(c, &q);
    let rr1 = mtch(c, &num, &m2(c, &f1w, &g1w))?;
    let rr2 = mtch(c, &den, &m2(c, &f2w, &g2w))?;
    if rr1.is_some_and(|m| !m.0.is_empty()) && rr2.is_some_and(|m| !m.0.is_empty()) {
        return Ok(Some("type4".into()));
    }
    Ok(None)
}

/// `check_nonlinear_3eq_order1(eq, func, func_coef)` (normalizes `eq`).
pub(super) fn check_nonlinear_3eq_order1(
    c: &Context,
    eq: &mut [Expr],
    func: &[FuncEntry],
    m: &FuncCoeff,
) -> Result<Option<String>> {
    let (Some(xt), Some(yt), Some(zt)) = (single(&func[0]), single(&func[1]), single(&func[2]))
    else {
        return Ok(None);
    };
    let (xt, yt, zt) = (xt.clone(), yt.clone(), zt.clone());
    let t = first_t(c, &eq[0])?;
    let (u, v, w) = (dummy(c, "u"), dummy(c, "v"), dummy(c, "w"));
    let ex = [xt.clone(), yt.clone(), zt.clone(), t.clone()];
    let a = wild(c, "a", &ex)?;
    let b = wild(c, "b", &ex)?;
    let cw = wild(c, "c", &ex)?;
    let f = wild(c, "f", &[])?;
    let f1 = wild(c, "F1", &[])?;
    let f2 = wild(c, "F2", &[])?;
    let f3 = wild(c, "F3", &[])?;
    for i in 0..3 {
        let co = fc(m, i, &func[i][0], 1)?;
        let mut eqs = c.zero();
        for term in add_args(c, &eq[i]) {
            eqs = a2(c, &eqs, &div(c, &term, &co));
        }
        eq[i] = eqs;
    }
    let dx = diff(c, &xt, &t)?;
    let dy = diff(c, &yt, &t)?;
    let dz = diff(c, &zt, &t)?;
    let solvable = |ra: &Expr, rb: &Expr, rc: &Expr| -> Result<bool> {
        let (n1, d1) = numer_denom(c, ra);
        let (n2, d2) = numer_denom(c, rb);
        let (n3, d3) = numer_denom(c, rc);
        let eqs = vec![
            sub(c, &m2(c, &n1, &u), &m2(c, &d1, &sub(c, &v, &w))),
            sub(c, &m2(c, &n2, &v), &m2(c, &d2, &sub(c, &w, &u))),
            sub(c, &m2(c, &n3, &w), &m2(c, &d3, &sub(c, &u, &v))),
        ];
        Ok(
            match c.solve(
                eqs,
                false,
                vec![u.clone(), v.clone()],
                true,
                SolveFlags::default(),
            )? {
                SolveOutput::Dict(d) => !d.is_empty(),
                SolveOutput::Dicts(d) => !d.is_empty(),
                SolveOutput::Tuples(t) => !t.is_empty(),
                SolveOutput::Exprs(e) => !e.is_empty(),
                _ => false,
            },
        )
    };
    // type1
    let r1 = mtch(
        c,
        &eq[0],
        &sub(c, &dx, &mul(c, vec![a.clone(), yt.clone(), zt.clone()])),
    )?;
    let r2 = mtch(
        c,
        &eq[1],
        &sub(c, &dy, &mul(c, vec![b.clone(), zt.clone(), xt.clone()])),
    )?;
    let r3 = mtch(
        c,
        &eq[2],
        &sub(c, &dz, &mul(c, vec![cw.clone(), xt.clone(), yt.clone()])),
    )?;
    if let (Some(r1), Some(r2), Some(r3)) = (&r1, &r2, &r3) {
        if !r1.0.is_empty()
            && !r2.0.is_empty()
            && !r3.0.is_empty()
            && solvable(
                &match_get(c, r1, &a),
                &match_get(c, r2, &b),
                &match_get(c, r3, &cw),
            )?
        {
            return Ok(Some("type1".into()));
        }
    }
    // type2
    let r = mtch(
        c,
        &eq[0],
        &sub(c, &dx, &mul(c, vec![yt.clone(), zt.clone(), f.clone()])),
    )?;
    let (mut q1, mut q2, mut q3) = (r1.clone(), r2.clone(), r3.clone());
    if let Some(r) = &r {
        let rf = match_get(c, r, &f);
        let s1 = mtch(c, &c.collect_const(&rf, &[], true)?, &m2(c, &a, &f))?;
        let Some(s1) = s1 else {
            return Err(Error::Type("'NoneType' object is not subscriptable".into()));
        };
        let s1f = match_get(c, &s1, &f);
        q2 = mtch(
            c,
            &div(c, &sub(c, &dy, &eq[1]), &s1f),
            &mul(c, vec![b.clone(), zt.clone(), xt.clone()]),
        )?;
        q3 = mtch(
            c,
            &div(c, &sub(c, &dz, &eq[2]), &s1f),
            &mul(c, vec![cw.clone(), xt.clone(), yt.clone()]),
        )?;
        q1 = Some(s1);
    }
    if let (Some(r1), Some(r2), Some(r3)) = (&q1, &q2, &q3) {
        if !r1.0.is_empty()
            && !r2.0.is_empty()
            && !r3.0.is_empty()
            && solvable(
                &match_get(c, r1, &a),
                &match_get(c, r2, &b),
                &match_get(c, r3, &cw),
            )?
        {
            return Ok(Some("type2".into()));
        }
    }
    let _ = (f1, f2, f3);
    Ok(None)
}
