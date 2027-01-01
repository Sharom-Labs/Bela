//! Simplifying the solutions of linear systems: `simpsol`, `_simpsol` and
//! `_solsimp` of `systems.py`.
use std::cell::Cell;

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

/// The work to remove roots from the denominators of one system's solution. Those
/// with the roots of a cubic can take much more, and get longer by it.
const ROOTS: u64 = 4_000_000;

/// Whether `e` has the roots of a cubic as Cardano's formula gives them: a cube
/// root of a sum with another root.
fn has_roots_of_cubics(c: &Context, e: &Expr) -> bool {
    let is_root = |e: &Expr| match e.node() {
        Node::Pow([_, n]) => crate::assume::facts(n).integer() == Some(false),
        _ => false,
    };
    has_where(e, |e| match e.node() {
        Node::Pow([base, n]) => {
            crate::assume::facts(&m2(c, n, &int(c, 2))).integer() == Some(false)
                && has_where(base, |inner| is_add(inner) && has_where(inner, is_root))
        }
        _ => false,
    })
}

/// `ratsimp(radsimp(coeff))`, or `None` if it takes more than what is `left` of
/// the work. The roots of a cubic stay: the norm of a denominator with them has
/// numbers of thousands of digits.
fn without_roots(c: &Context, coeff: &Expr, left: &Cell<u64>) -> Result<Option<Expr>> {
    if left.get() == 0 || has_roots_of_cubics(c, coeff) {
        return Ok(None);
    }
    let found = bela_par::work::limited(left.get(), || {
        c.radsimp(coeff, true, 4).and_then(|e| c.ratsimp(&e))
    });
    left.set(found.as_ref().map_or(0, |(_, used)| left.get() - used));
    let Some((found, _)) = found else {
        let _ = crate::build::take_pending_error();
        // It can also have been the user who stopped it.
        bela_core::interrupt::check_work()?;
        return Ok(None);
    };
    found.map(Some)
}

/// `simpcoeff(coeff, wrt2)`.
fn simpcoeff(c: &Context, coeff: &Expr, wrt2: Option<&[Expr]>, left: &Cell<u64>) -> Result<Expr> {
    let mut coeff = together(c, coeff)?;
    if crate::ode::series::is_polynomial_all(c, &coeff) {
        coeff = without_roots(c, &coeff, left)?.unwrap_or(coeff);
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
fn simp_coeff_dep(
    c: &Context,
    expr: &Expr,
    wrt1: &[Expr],
    wrt2: Option<&[Expr]>,
    left: &Cell<u64>,
) -> Result<Expr> {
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
        let mut cf = simpcoeff(c, &cf, wrt2, left)?;
        if let Some(w2) = wrt2 {
            cf = simp_coeff_dep(c, &cf, w2, None, left)?;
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
    left: &Cell<u64>,
) -> Result<Expr> {
    let mut r = rhs_.clone();
    if !rep.is_empty() {
        r = subs_dict(c, &r, rep)?;
    }
    let r = c.factor_terms(&r, false, false, true);
    let r = simp_coeff_dep(c, &r, wrt1, wrt2, left)?;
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
    let left = Cell::new(ROOTS);
    sol.iter()
        .map(|s| {
            let value = simprhs(c, &rhs(s), &rep, wrt1, wrt2, &left)?;
            eq(c, &lhs(s), &value)
        })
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
