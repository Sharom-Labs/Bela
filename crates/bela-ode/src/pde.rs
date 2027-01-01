//! `sympy/solvers/pde.py`: first order linear partial differential
//! equations in two variables (`pdsolve`, `classify_pde`, `checkpdesol`)
//! and separation of variables (`pde_separate`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Compound, Context, Expr, Node};
use crate::function::FunctionHead;
use crate::ode::deutils::{ode_order, preprocess};
use crate::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
use crate::ode::util::*;
use crate::solve::{SolveFlags, SolveOutput};
use crate::{Error, Result};

/// The PDE hints, most preferred first.
pub const PDE_ALLHINTS: &[&str] = &[
    "1st_linear_constant_coeff_homogeneous",
    "1st_linear_constant_coeff",
    "1st_linear_constant_coeff_Integral",
    "1st_linear_variable_coeff",
];

/// The coefficients of `b*fx + c*fy + d*f + e`.
#[derive(Clone, Debug)]
pub struct PdeMatch {
    pub b: Expr,
    pub c: Expr,
    pub d: Expr,
    pub e: Expr,
}

/// `classify_pde(eq, func, dict=True)`.
#[derive(Clone, Debug)]
pub struct PdeClassification {
    pub order: usize,
    pub hints: Vec<(String, PdeMatch)>,
    pub default: Option<String>,
    /// `ordered_hints`; `None` when `classify_pde` returned early.
    pub ordered: Option<Vec<String>>,
    /// `classify_pde` returned a tuple although `dict=True` was asked (an
    /// equation with a nonzero right-hand side).
    pub as_tuple: bool,
}

/// `classify_pde(eq, func, dict, prep)`.
pub fn classify_pde(
    c: &Context,
    eq: &Expr,
    func: Option<&Expr>,
    prep: bool,
) -> Result<PdeClassification> {
    if let Some(f) = func {
        if f.args().len() != 2 {
            return not_impl(
                "Right now only partial differential equations of two variables are supported",
            );
        }
    }
    let func = match func {
        Some(f) if !prep => f.clone(),
        _ => {
            let (_, f) = preprocess(c, eq, func)?;
            func.cloned().unwrap_or(f)
        }
    };
    let mut eq = eq.clone();
    if is_eq(&eq) {
        if !rhs(&eq).is_zero() {
            let mut r = classify_pde(c, &sub(c, &lhs(&eq), &rhs(&eq)), Some(&func), true)?;
            r.as_tuple = true;
            return Ok(r);
        }
        eq = lhs(&eq);
    }
    let f = head(&func).ok_or_else(|| Error::InvalidArgument("not a function".into()))?;
    let x = func.args()[0].clone();
    let y = func.args()[1].clone();
    let fxy = apply(c, &f, &[x.clone(), y.clone()])?;
    let fx = diff(c, &fxy, &x)?;
    let fy = diff(c, &fxy, &y)?;
    let order = ode_order(&eq, &fxy);
    let mut out = PdeClassification {
        order,
        hints: vec![],
        default: None,
        ordered: None,
        as_tuple: false,
    };
    if order == 0 {
        return Ok(out);
    }
    let eq = expand(c, &eq)?;
    let a = wild(c, "a", std::slice::from_ref(&fxy))?;
    let ex4 = [fxy.clone(), fx.clone(), fy.clone(), x.clone(), y.clone()];
    let b = wild(c, "b", &ex4)?;
    let cw = wild(c, "c", &ex4)?;
    let d = wild(c, "d", &ex4)?;
    let e = wild(c, "e", &[fxy.clone(), fx.clone(), fy.clone()])?;
    let n = wild(c, "n", &[x.clone(), y.clone()])?;
    let mut reduced_eq = eq.clone();
    if is_add(&eq) {
        let mut power: Option<Expr> = None;
        // combinations_with_replacement((x, y), order)
        for k in 0..=order {
            let mut vc = vec![];
            if order - k > 0 {
                vc.push((x.clone(), c.integer((order - k) as i64)));
            }
            if k > 0 {
                vc.push((y.clone(), c.integer(k as i64)));
            }
            let dd = diff_vc(c, &fxy, &vc)?;
            let co = coeff(c, &eq, &dd);
            if co.is_one() {
                continue;
            }
            if let Some(m) = mtch(c, &co, &m2(c, &a, &pow(c, &fxy, &n)))? {
                if get(&m, &a).is_some_and(|v| !v.is_zero()) {
                    let mn = get0(c, &m, &n);
                    let lower = match &power {
                        None => true,
                        Some(p) => crate::assume::facts(&sub(c, &mn, p)).negative() == Some(true),
                    };
                    if lower {
                        power = Some(mn);
                    }
                }
            }
        }
        if let Some(p) = power.filter(|p| !p.is_zero()) {
            let den = pow(c, &fxy, &p);
            reduced_eq = add(c, args(&eq).iter().map(|t| div(c, t, &den)).collect());
        }
    }
    if order == 1 {
        let reduced_eq = collect(c, &reduced_eq, std::slice::from_ref(&fxy), None)?;
        let pat = add(
            c,
            vec![m2(c, &b, &fx), m2(c, &cw, &fy), m2(c, &d, &fxy), e.clone()],
        );
        if let Some(r) = mtch(c, &reduced_eq, &pat)? {
            let m = PdeMatch {
                b: get0(c, &r, &b),
                c: get0(c, &r, &cw),
                d: get0(c, &r, &d),
                e: get0(c, &r, &e),
            };
            if m.e.is_zero() {
                out.hints
                    .push(("1st_linear_constant_coeff_homogeneous".into(), m));
            } else if !a2(c, &powi(c, &m.b, 2), &powi(c, &m.c, 2)).is_zero() {
                out.hints
                    .push(("1st_linear_constant_coeff".into(), m.clone()));
                out.hints
                    .push(("1st_linear_constant_coeff_Integral".into(), m));
            }
        } else {
            let ex3 = [fxy.clone(), fx.clone(), fy.clone()];
            let b = wild(c, "b", &ex3)?;
            let cw = wild(c, "c", &ex3)?;
            let d = wild(c, "d", &ex3)?;
            let pat = add(
                c,
                vec![m2(c, &b, &fx), m2(c, &cw, &fy), m2(c, &d, &fxy), e.clone()],
            );
            if let Some(r) = mtch(c, &reduced_eq, &pat)? {
                out.hints.push((
                    "1st_linear_variable_coeff".into(),
                    PdeMatch {
                        b: get0(c, &r, &b),
                        c: get0(c, &r, &cw),
                        d: get0(c, &r, &d),
                        e: get0(c, &r, &e),
                    },
                ));
            }
        }
    }
    let ordered: Vec<String> = PDE_ALLHINTS
        .iter()
        .filter(|h| out.hints.iter().any(|(k, _)| k == *h))
        .map(|h| h.to_string())
        .collect();
    out.default = ordered.first().cloned();
    out.ordered = Some(ordered);
    Ok(out)
}

/// What `pdsolve` returns: a solution, or for `hint='all'` the dict.
#[derive(Clone, Debug)]
pub enum PdsolveOut {
    Sol(Expr),
    All(Vec<(String, PdeAllValue)>),
}

#[derive(Clone, Debug)]
pub enum PdeAllValue {
    Sol(Expr),
    Hint(Option<String>),
    Order(usize),
    Failed(Error),
}

/// `pdsolve(eq, func, hint, solvefun)`.
pub fn pdsolve(
    c: &Context,
    eq: &Expr,
    func: Option<&Expr>,
    hint: &str,
    solvefun: &FunctionHead,
) -> Result<PdsolveOut> {
    // _desolve(type='pde')
    let mut eq = if is_eq(eq) {
        sub(c, &lhs(eq), &rhs(eq))
    } else {
        eq.clone()
    };
    let (e, func) = preprocess(c, &eq, func)?;
    eq = e;
    let cl = classify_pde(c, &eq, Some(&func), false)?;
    if cl.default.is_none() {
        if !PDE_ALLHINTS.contains(&hint) && hint != "default" {
            return value_err(format!("Hint not recognized: {hint}"));
        }
        let ordered = cl.ordered.clone().unwrap_or_default();
        if !ordered.iter().any(|h| h == hint) && hint != "default" {
            return value_err(format!("PDE {} does not match hint {hint}", sstr(&eq)));
        }
        if cl.order == 0 {
            return value_err(format!(
                "{} is not a solvable differential equation in {}",
                sstr(&eq),
                sstr(&func)
            ));
        }
        return not_impl(format!("psolve: Cannot solve {}", sstr(&eq)));
    }
    let get = |h: &str| {
        cl.hints
            .iter()
            .find(|(k, _)| k == h)
            .map(|(_, v)| v.clone())
    };
    if hint == "default" {
        let h = cl.default.clone().unwrap();
        let m = get(&h).unwrap();
        return Ok(PdsolveOut::Sol(helper_simplify(
            c, &eq, &h, &func, &m, solvefun,
        )?));
    }
    if ["all", "all_Integral", "best"].contains(&hint) {
        let mut gethints: Vec<String> = cl.hints.iter().map(|(k, _)| k.clone()).collect();
        if hint == "all_Integral" {
            let ints: Vec<String> = gethints
                .iter()
                .filter_map(|h| h.strip_suffix("_Integral").map(str::to_string))
                .collect();
            gethints.retain(|h| !ints.contains(h));
        }
        let full = classify_pde(c, &eq, None, true)?;
        let mut out = vec![
            ("order".to_string(), PdeAllValue::Order(full.order)),
            (
                "default".to_string(),
                PdeAllValue::Hint(full.default.clone()),
            ),
        ];
        let mut failed = vec![];
        for h in &gethints {
            let m = get(h).unwrap();
            match helper_simplify(c, &eq, h, &func, &m, solvefun) {
                Ok(s) => out.push((h.clone(), PdeAllValue::Sol(s))),
                Err(Error::NotImplemented(e)) => {
                    failed.push((h.clone(), PdeAllValue::Failed(Error::NotImplemented(e))))
                }
                Err(e) => return Err(e),
            }
        }
        out.extend(failed);
        return Ok(PdsolveOut::All(out));
    }
    if !PDE_ALLHINTS.contains(&hint) {
        return value_err(format!("Hint not recognized: {hint}"));
    }
    let Some(m) = get(hint) else {
        return value_err(format!("PDE {} does not match hint {hint}", sstr(&eq)));
    };
    Ok(PdsolveOut::Sol(helper_simplify(
        c, &eq, hint, &func, &m, solvefun,
    )?))
}

fn helper_simplify(
    c: &Context,
    eq: &Expr,
    hint: &str,
    func: &Expr,
    m: &PdeMatch,
    solvefun: &FunctionHead,
) -> Result<Expr> {
    let base = hint.strip_suffix("_Integral").unwrap_or(hint);
    let sol = match base {
        "1st_linear_constant_coeff_homogeneous" => {
            constant_coeff_homogeneous(c, func, m, solvefun)?
        }
        "1st_linear_constant_coeff" => constant_coeff(c, func, m, solvefun)?,
        _ => variable_coeff(c, eq, func, m, solvefun)?,
    };
    // _handle_Integral
    if hint == "1st_linear_constant_coeff" {
        return simplify(c, &doit(c, &sol)?);
    }
    Ok(sol)
}

fn constant_coeff_homogeneous(
    c: &Context,
    func: &Expr,
    m: &PdeMatch,
    solvefun: &FunctionHead,
) -> Result<Expr> {
    let (x, y) = (&func.args()[0], &func.args()[1]);
    let (b, cc, d) = (&m.b, &m.c, &m.d);
    let bc = a2(c, &powi(c, b, 2), &powi(c, cc, 2));
    let e = exp(
        c,
        &m2(
            c,
            &div(c, &neg(c, d), &bc),
            &a2(c, &m2(c, b, x), &m2(c, cc, y)),
        ),
    )?;
    let arg = sub(c, &m2(c, cc, x), &m2(c, b, y));
    eq(c, func, &m2(c, &e, &apply(c, solvefun, &[arg])?))
}

fn constant_coeff(c: &Context, func: &Expr, m: &PdeMatch, solvefun: &FunctionHead) -> Result<Expr> {
    let xi = symbol(c, "xi");
    let eta = symbol(c, "eta");
    let (x, y) = (&func.args()[0], &func.args()[1]);
    let (b, cc, d) = (&m.b, &m.c, &m.d);
    let e = neg(c, &m.e);
    let bc = a2(c, &powi(c, b, 2), &powi(c, cc, 2));
    let expterm = exp(c, &m2(c, &div(c, &neg(c, d), &bc), &xi))?;
    let functerm = apply(c, solvefun, std::slice::from_ref(&eta))?;
    let eqs = vec![
        sub(c, &a2(c, &m2(c, b, x), &m2(c, cc, y)), &xi),
        sub(c, &sub(c, &m2(c, cc, x), &m2(c, b, y)), &eta),
    ];
    let solvedict = match c.solve(
        eqs,
        false,
        vec![x.clone(), y.clone()],
        true,
        SolveFlags::default(),
    )? {
        SolveOutput::Dict(d) => d,
        SolveOutput::Dicts(mut ds) if !ds.is_empty() => ds.remove(0),
        _ => vec![],
    };
    let integrand = subs_dict(c, &m2(c, &powi(c, &expterm, -1), &e), &solvedict)?;
    let upper = a2(c, &m2(c, b, x), &m2(c, cc, y));
    let genterm = m2(
        c,
        &powi(c, &bc, -1),
        &integral_lim(c, &integrand, &xi, None, Some(&upper))?,
    );
    let body = m2(c, &expterm, &a2(c, &functerm, &genterm));
    let s = c.subs_new(
        &body,
        vec![eta.clone(), xi.clone()],
        vec![sub(c, &m2(c, cc, x), &m2(c, b, y)), upper],
    )?;
    eq(c, func, &s)
}

/// `_simplify_variable_coeff(sol, syms, func, funcarg)`.
fn simplify_variable_coeff(
    c: &Context,
    sol: &Expr,
    syms: &[Expr],
    func: &FunctionHead,
    funcarg: &Expr,
    chart: Option<(&Expr, &Expr)>,
) -> Result<Expr> {
    let eta = symbol(c, "eta");
    let fa = apply(c, func, std::slice::from_ref(funcarg))?;
    let mut final_ = sol.clone();
    for s in syms {
        final_ = subs(c, sol, s, &fa)?;
    }
    let mut final_ = subs(c, &final_, &eta, funcarg)?;
    // With `eta = y**3`, the coordinate comes back as `(y**3)**(1/3)`, which
    // is `y` in the chart only. The solution goes on with `y` itself.
    if let Some((inverse, y)) = chart {
        let back = subs(c, inverse, &eta, funcarg)?;
        if back != *y {
            final_ = subs(c, &final_, &back, y)?;
        }
    }
    simplify(c, &final_)
}

fn dsolve_one(c: &Context, eq: &Expr, func: &Expr, hint: &str) -> Result<Expr> {
    let opts = OdeOpts {
        hint: hint.to_string(),
        n: Some(6),
        ..OdeOpts::default()
    };
    match dsolve(c, eq, Some(func), true, &opts)? {
        DsolveOut::Sols(s) if s.first().is_some_and(|s| !is_eq(s)) => {
            not_impl("Cannot solve the partial differential equation: no solution along x or y")
        }
        DsolveOut::Sols(s) if s.len() == 1 => Ok(s[0].clone()),
        DsolveOut::Sols(s) => Ok(s
            .first()
            .cloned()
            .ok_or_else(|| Error::Index("list index out of range".into()))?),
        DsolveOut::All(_) => unreachable!(),
    }
}

fn free_minus(c: &Context, e: &Expr, minus: &[&Expr]) -> Vec<Expr> {
    let mut drop = crate::hash::ExprSet::default();
    for m in minus {
        drop.extend(free(c, m));
    }
    let mut v: Vec<Expr> = free(c, e)
        .into_iter()
        .filter(|s| !drop.contains(s))
        .collect();
    crate::order::ordered(&mut v);
    v
}

/// `solve` finds no inverse of the characteristics. SymPy takes the first
/// entry of the empty list and raises `IndexError`.
fn no_chart() -> Error {
    Error::NotImplemented(
        "Cannot solve the partial differential equation: no inverse of its characteristics".into(),
    )
}

fn variable_coeff(
    c: &Context,
    _eq: &Expr,
    func: &Expr,
    m: &PdeMatch,
    solvefun: &FunctionHead,
) -> Result<Expr> {
    let eta = symbol(c, "eta");
    let f = head(func).unwrap();
    let (x, y) = (&func.args()[0], &func.args()[1]);
    let (b, cc, d) = (&m.b, &m.c, &m.d);
    let e = neg(c, &m.e);
    if d.is_zero() && (b.is_zero() || cc.is_zero()) {
        if !cc.is_zero() {
            let tsol = integrate(c, &div(c, &e, cc), y)?;
            let r = a2(c, &apply(c, solvefun, std::slice::from_ref(x))?, &tsol);
            return eq(c, func, &r);
        }
        if !b.is_zero() {
            let tsol = integrate(c, &div(c, &e, b), x)?;
            let r = a2(c, &apply(c, solvefun, std::slice::from_ref(y))?, &tsol);
            return eq(c, func, &r);
        }
    }
    let xy = [x.clone(), y.clone()];
    if cc.is_zero() {
        let fx = apply(c, &f, std::slice::from_ref(x))?;
        let plode = add(
            c,
            vec![m2(c, &diff(c, &fx, x)?, b), m2(c, d, &fx), neg(c, &e)],
        );
        let sol = dsolve_one(c, &plode, &fx, "default")?;
        let mut syms = free_minus(c, &sol, &[&plode]);
        syms.retain(|s| !xy.contains(s));
        let r = simplify_variable_coeff(c, &rhs(&sol), &syms, solvefun, y, None)?;
        return eq(c, func, &r);
    }
    if b.is_zero() {
        let fy = apply(c, &f, std::slice::from_ref(y))?;
        let plode = add(
            c,
            vec![m2(c, &diff(c, &fy, y)?, cc), m2(c, d, &fy), neg(c, &e)],
        );
        let sol = dsolve_one(c, &plode, &fy, "default")?;
        let mut syms = free_minus(c, &sol, &[&plode]);
        syms.retain(|s| !xy.contains(s));
        let r = simplify_variable_coeff(c, &rhs(&sol), &syms, solvefun, x, None)?;
        return eq(c, func, &r);
    }
    let dummyf = FunctionHead::undefined("d", &[])?;
    let dx = apply(c, &dummyf, std::slice::from_ref(x))?;
    let h = subs(c, &div(c, cc, b), y, &dx)?;
    let sol = dsolve_one(c, &sub(c, &diff(c, &dx, x)?, &h), &dx, "default")?;
    let mut solsym = free_minus(c, &sol, &[&h]);
    solsym.retain(|s| !xy.contains(s));
    if solsym.len() != 1 {
        return not_impl(
            "Cannot solve the partial differential equation due to inability of constantsimp",
        );
    }
    let solsym = &solsym[0];
    // These inverses define a local characteristic chart. The characteristic
    // ODE has already divided by b, so there is no claim on its singular locus.
    let chart = SolveFlags {
        generic_affine: true,
        ..SolveFlags::default()
    };
    let etat = solve_list(c, &sol, solsym, chart.clone())?
        .first()
        .cloned()
        .ok_or_else(no_chart)?;
    let etat = subs(c, &etat, &dx, y)?;
    let ysub = solve_list(c, &sub(c, &eta, &etat), y, chart)?
        .first()
        .cloned()
        .ok_or_else(no_chart)?;
    let fx = apply(c, &f, std::slice::from_ref(x))?;
    let deq = subs(
        c,
        &add(
            c,
            vec![m2(c, b, &diff(c, &fx, x)?), m2(c, d, &fx), neg(c, &e)],
        ),
        y,
        &ysub,
    )?;
    let final_ = rhs(&dsolve_one(c, &deq, &fx, "1st_linear")?);
    let mut finsyms = free_minus(c, &final_, &[&deq]);
    finsyms.retain(|s| !xy.contains(s));
    let r = simplify_variable_coeff(c, &final_, &finsyms, solvefun, &etat, Some((&ysub, y)))?;
    eq(c, func, &r)
}

/// `checkpdesol(pde, sol, func, solve_for_func)` for one solution: `(passed,
/// residual)`, or several when solving for `func` gave several.
pub fn checkpdesol(
    c: &Context,
    pde: &Expr,
    sol: &Expr,
    func: &Expr,
    solve_for_func: bool,
) -> Result<Vec<(bool, Expr)>> {
    let pde = if is_eq(pde) {
        pde.clone()
    } else {
        eq(c, pde, &c.zero())?
    };
    let mut sol = if is_eq(sol) {
        sol.clone()
    } else {
        eq(c, func, sol)?
    };
    if is_eq(&sol) && rhs(&sol) == *func {
        sol = eq(c, &rhs(&sol), &lhs(&sol))?;
    }
    let solved = lhs(&sol) == *func && !has(&rhs(&sol), func);
    if solve_for_func && !solved {
        let r = solve_list(c, &sol, func, SolveFlags::default())?;
        if !r.is_empty() {
            let mut out = vec![];
            for t in r {
                out.extend(checkpdesol(c, &pde, &eq(c, func, &t)?, func, false)?);
            }
            return Ok(out);
        }
    }
    if lhs(&sol) == *func {
        let p = sub(c, &lhs(&pde), &rhs(&pde));
        let s = simplify(c, &doit(c, &subs(c, &p, func, &rhs(&sol))?)?)?;
        return Ok(vec![(
            s.is_zero() && crate::ode::util::is_integer_lit(&s),
            s,
        )]);
    }
    not_impl(format!(
        "Unable to test if {} is a solution to {}.",
        sstr(&sol),
        sstr(&pde)
    ))
}

/// `pde_separate(eq, fun, sep, strategy)`: `[lhs, rhs]` or `None`.
pub fn pde_separate(
    c: &Context,
    eq_: &Expr,
    fun: &Expr,
    sep: &[Expr],
    add_strategy: bool,
) -> Result<Option<Vec<Expr>>> {
    // `Eq(0, 0)` is `True`, not an Equality, so SymPy recurses to its
    // RecursionError: the recursion goes through the guard.
    let eq_ = if is_eq(eq_) {
        if !rhs(eq_).is_zero() {
            let e = eq(c, &sub(c, &lhs(eq_), &rhs(eq_)), &c.zero())?;
            return crate::recursion::nested(|| pde_separate(c, &e, fun, sep, add_strategy))?;
        }
        eq_.clone()
    } else {
        let e = eq(c, eq_, &c.zero())?;
        return crate::recursion::nested(|| pde_separate(c, &e, fun, sep, add_strategy))?;
    };
    let orig_args: Vec<Expr> = fun.args().to_vec();
    let subs_args: Vec<Expr> = sep.iter().flat_map(|s| s.args().to_vec()).collect();
    let functions = if add_strategy {
        add(c, sep.to_vec())
    } else {
        mul(c, sep.to_vec())
    };
    if subs_args.len() != orig_args.len() {
        return value_err("Variable counts do not match");
    }
    for (i, a) in subs_args.iter().enumerate() {
        if subs_args[..i].contains(a) {
            return value_err("Duplicate substitution arguments detected");
        }
    }
    if !orig_args.iter().all(|a| subs_args.contains(a))
        || !subs_args.iter().all(|a| orig_args.contains(a))
    {
        return value_err("Arguments do not match");
    }
    let mut result = doit(c, &subs(c, &lhs(&eq_), fun, &functions)?)?;
    if !add_strategy {
        let mut e = c.zero();
        for i in args(&result) {
            e = a2(c, &e, &div(c, &i, &functions));
        }
        result = e;
    }
    let svar = &subs_args[0];
    let dvar = &subs_args[1..];
    separate(c, &result, svar, dvar)
}

/// `_separate(eq, dep, others)`.
fn separate(c: &Context, eq: &Expr, dep: &Expr, others: &[Expr]) -> Result<Option<Vec<Expr>>> {
    let has_others = |e: &Expr| others.iter().any(|o| has(e, o));
    let mut terms: Vec<Expr> = vec![];
    for term in args(eq) {
        if is_mul(&term) {
            for i in args(&term) {
                if is_derivative(&i) && !has_others(&i) && !terms.contains(&term) {
                    terms.push(term.clone());
                }
            }
        } else if is_derivative(&term) && !has_others(&term) && !terms.contains(&term) {
            terms.push(term.clone());
        }
    }
    let mut divs: Vec<Expr> = vec![];
    for term in &terms {
        let (ext, sep) = as_independent(c, &expand(c, term)?, std::slice::from_ref(dep), None);
        if has_others(&sep) {
            return Ok(None);
        }
        if !divs.contains(&ext) {
            divs.push(ext);
        }
    }
    let mut eq = eq.clone();
    if !divs.is_empty() {
        let mut parts = vec![];
        for term in args(&eq) {
            parts.push(simplify(
                c,
                &add(c, divs.iter().map(|i| div(c, &term, i)).collect()),
            )?);
        }
        eq = add(c, parts);
    }
    let mut divs: Vec<Expr> = vec![];
    let mut l = c.zero();
    let mut r = c.zero();
    for term in args(&eq) {
        if !has_others(&term) {
            l = a2(c, &l, &term);
            continue;
        }
        let te = expand(c, &term)?;
        let (_, sep) = as_independent(c, &te, std::slice::from_ref(dep), None);
        if has_others(&sep) {
            return Ok(None);
        }
        if !divs.contains(&sep) {
            divs.push(sep);
        }
        r = sub(c, &r, &te);
    }
    let fulldiv = add(c, divs);
    let l = expand(c, &simplify(c, &div(c, &l, &fulldiv))?)?;
    let r = expand(c, &simplify(c, &div(c, &r, &fulldiv))?)?;
    if has_others(&l) || has(&r, dep) {
        return Ok(None);
    }
    Ok(Some(vec![l, r]))
}

#[allow(dead_code)]
fn is_subs(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Subs, _))
}
