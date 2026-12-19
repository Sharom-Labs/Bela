//! Simplifying the solutions of linear systems: `simpsol`, `_simpsol` and
//! `_solsimp` of `systems.py`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::ode::util::*;

/// `canonicalise(a)` of `simpdep`.
fn canonicalise(c: &Context, a: &Expr, wrt1: &[Expr]) -> Result<Expr> {
    let a = c.factor_terms(a, false, false, true);
    let (num, den) = numer_denom(c, &a);
    let num = expand_mul(c, &num);
    let num = collect(c, &num, wrt1, None)?;
    Ok(div(c, &num, &den))
}

/// `simpdep(term, wrt1)`.
fn simpdep(c: &Context, term: &Expr, wrt1: &[Expr]) -> Result<Expr> {
    let term = powsimp(c, term);
    let mut rep = vec![];
    for e in atoms_where(&term, |n| is_func(n, Func::Exp)) {
        rep.push((e.clone(), exp(c, &canonicalise(c, &e.args()[0], wrt1)?)?));
    }
    subs_dict(c, &term, &rep)
}

/// `simpcoeff(coeff, wrt2)`.
fn simpcoeff(c: &Context, coeff: &Expr, wrt2: Option<&[Expr]>) -> Result<Expr> {
    let mut coeff = together(c, coeff)?;
    if crate::ode::series::is_polynomial_all(c, &coeff) {
        coeff = c.ratsimp(&c.radsimp(&coeff, true, 4)?)?;
    }
    let syms: Vec<Expr> = match wrt2 {
        Some(w) => {
            let mut rest: Vec<Expr> = free(c, &coeff)
                .into_iter()
                .filter(|s| !w.contains(s))
                .collect();
            crate::order::ordered(&mut rest);
            w.iter().cloned().chain(rest).collect()
        }
        None => {
            let mut v: Vec<Expr> = free(c, &coeff).into_iter().collect();
            crate::order::ordered(&mut v);
            v
        }
    };
    let coeff = collect(c, &coeff, &syms, None)?;
    together(c, &coeff)
}

/// `simp_coeff_dep(expr, wrt1, wrt2)`.
fn simp_coeff_dep(c: &Context, expr: &Expr, wrt1: &[Expr], wrt2: Option<&[Expr]>) -> Result<Expr> {
    let has1 = |e: &Expr| wrt1.iter().any(|w| has(e, w));
    // expand_mul_mod: expand (deep=False) the products with a dependent sum
    let expanded = c.replace_walk(expr, true, &mut |n| {
        if is_mul(n) && args(n).iter().any(|a| is_add(a) && has1(a)) {
            let h = crate::build::expand::Hints {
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
            return Ok(Some(c.expand_hints(n, &h)?));
        }
        Ok(None)
    })?;
    let mut dc: Vec<(Expr, Expr)> = vec![];
    for term in add_args(c, &expanded) {
        let (mut coeff, mut dep) = as_independent(c, &term, wrt1, Some(false));
        dep = simpdep(c, &dep, wrt1)?;
        if !dep.is_one() {
            let dep2 = c.factor_terms(&dep, false, false, true);
            if !has1(&dep2) {
                coeff = m2(c, &coeff, &dep2);
                dep = c.one();
            }
        }
        match dc.iter_mut().find(|(k, _)| *k == dep) {
            Some(e) => e.1 = a2(c, &e.1, &coeff),
            None => dc.push((dep, coeff)),
        }
    }
    let mut terms = vec![];
    for (d, cf) in dc {
        let mut cf = simpcoeff(c, &cf, wrt2)?;
        if let Some(w2) = wrt2 {
            cf = simp_coeff_dep(c, &cf, w2, None)?;
        }
        terms.push(m2(c, &cf, &d));
    }
    Ok(add(c, terms))
}

/// `simprhs(rhs, rep, wrt1, wrt2)`.
fn simprhs(
    c: &Context,
    rhs_: &Expr,
    rep: &[(Expr, Expr)],
    wrt1: &[Expr],
    wrt2: Option<&[Expr]>,
) -> Result<Expr> {
    let mut r = rhs_.clone();
    if !rep.is_empty() {
        r = subs_dict(c, &r, rep)?;
    }
    let r = c.factor_terms(&r, false, false, true);
    let r = simp_coeff_dep(c, &r, wrt1, wrt2)?;
    Ok(c.signsimp(&r, true))
}

/// `simpsol(sol, wrt1, wrt2, doit)`.
pub fn simpsol(
    c: &Context,
    sol: &[Expr],
    wrt1: &[Expr],
    wrt2: Option<&[Expr]>,
    doit_: bool,
) -> Result<Vec<Expr>> {
    let mut rep = vec![];
    if doit_ {
        for s in sol {
            for i in atoms_where(s, is_integral) {
                if !rep.iter().any(|(k, _): &(Expr, Expr)| *k == i) {
                    let v = doit(c, &c.factor_terms(&i, false, false, true))?;
                    rep.push((i, v));
                }
            }
        }
    }
    sol.iter()
        .map(|s| eq(c, &lhs(s), &simprhs(c, &rhs(s), &rep, wrt1, wrt2)?))
        .collect()
}

/// `_simpsol(soleq)`.
pub fn simpsol_one(c: &Context, soleq: &Expr) -> Result<Expr> {
    let l = lhs(soleq);
    let sol = powsimp(c, &rhs(soleq));
    let gens0 = atoms_where(&sol, |n| is_func(n, Func::Exp));
    let opts = bela_polytools::options::PolyOpts {
        expand: false,
        ..bela_polytools::options::PolyOpts::with_gens(&gens0)
    };
    let p = c.poly_new_opts(&sol, &opts)?;
    let gens: Vec<Expr> = if gens0.is_empty() {
        p.gens.clone()
    } else {
        gens0
            .iter()
            .map(|g| c.factor_terms(g, false, false, true))
            .collect()
    };
    let syms = [symbol(c, "C1"), symbol(c, "C2")];
    let mut terms = vec![];
    for (monom, coeff) in c.poly_terms(&p) {
        let coeff = c.piecewise_fold(&coeff, None)?;
        let coeff = if is_func(&coeff, Func::Piecewise) {
            let mut pairs = vec![];
            for pair in coeff.args() {
                let (e, cond) = (&pair.args()[0], &pair.args()[1]);
                let e2 = collect(c, &c.ratsimp(e)?, &syms, None)?;
                pairs.push(c.expr_cond_pair(&e2, cond));
            }
            c.func(Func::Piecewise, &pairs)?
        } else {
            collect(c, &c.ratsimp(&coeff)?, &syms, None)?
        };
        let mono = mul(
            c,
            gens.iter()
                .zip(&monom)
                .map(|(g, i)| powi(c, g, *i as i64))
                .collect(),
        );
        terms.push(m2(c, &coeff, &mono));
    }
    eq(c, &l, &add(c, terms))
}

/// `_solsimp(e, t)`.
pub fn solsimp(c: &Context, e: &Expr, t: &Expr) -> Result<Expr> {
    let (no_t, has_t) = as_independent(
        c,
        &powsimp(c, &expand_mul(c, e)),
        std::slice::from_ref(t),
        None,
    );
    let no_t = c.ratsimp(&no_t)?;
    let has_t = c.replace_walk(&has_t, true, &mut |n| match n.node() {
        Node::Func(Func::Exp, a) => Ok(Some(exp(c, &c.factor_terms(&a[0], false, false, true))?)),
        _ => Ok(None),
    })?;
    Ok(a2(c, &no_t, &has_t))
}
