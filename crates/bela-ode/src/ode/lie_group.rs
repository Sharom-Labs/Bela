//! `sympy/solvers/ode/lie_group.py`: the Lie group method for first
//! order ODEs, `infinitesimals` (with its heuristics) and `checkinfsol`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::branches::unchecked;
use super::deutils::{ode_order, preprocess};
use super::problem::OdeProblem;
use super::single::Matched;
use super::util::*;
use crate::Result;
use crate::build::predicates::ExprKind;
use crate::expr::{Context, Expr, Node};
use crate::function::FunctionHead;
use crate::pde::{PdsolveOut, pdsolve};
use crate::solve::{SolveFlags, SolveOutput};
use crate::{Error, Result as R};

/// The heuristics of `infinitesimals`, in the order tried.
pub const LIE_HEURISTICS: &[&str] = &[
    "abaco1_simple",
    "abaco1_product",
    "abaco2_similar",
    "abaco2_unique_unknown",
    "abaco2_unique_general",
    "linear",
    "function_sum",
    "bivariate",
    "chi",
];

/// The match of `LieGroup`: the user's `xi` and `eta`, and the parts `d`
/// and `e` of `d + e*f'(x)` (in terms of the dummy `y`) when the ODE has
/// that form.
#[derive(Clone, Debug)]
pub struct LieMatch {
    pub xi: Option<Expr>,
    pub eta: Option<Expr>,
    pub de: Option<(Expr, Expr, Expr)>,
}

/// One pair of infinitesimals `(xi, eta)` (in terms of `f(x)`).
pub type Inf = (Expr, Expr);

/// The expansions in these two are not counted elsewhere, and a slope with a
/// cubic root makes them long.
fn count_work(c: &Context, e: &Expr) {
    bela_par::work::charge_with(|| (c.count_ops(e).max(0) as usize).pow(2) / 2);
}

fn simplify(c: &Context, e: &Expr) -> Result<Expr> {
    count_work(c, e);
    bela_core::interrupt::check_work()?;
    super::util::simplify(c, e)
}

fn cancel(c: &Context, e: &Expr) -> Result<Expr> {
    count_work(c, e);
    bela_core::interrupt::check_work()?;
    super::util::cancel(c, e)
}

/// `LieGroup._matches`.
pub fn lie_group_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let (Some(xi), Some(eta)) = (&p.xi, &p.eta) else {
        return Ok(None);
    };
    if p.order() != 1 {
        return Ok(None);
    }
    let c = &p.c;
    let fx = &p.func;
    let df = p.df(1)?;
    let y = dummy(c, "y");
    let d = wild(c, "d", &[df.clone(), p.df(2)?])?;
    let e = wild(c, "e", std::slice::from_ref(&df))?;
    let col = collect(c, &p.eq, std::slice::from_ref(&df), Some(true))?;
    let de = match mtch(c, &col, &a2(c, &d, &m2(c, &e, &df)))? {
        Some(r) => Some((
            subs(c, &get0(c, &r, &d), fx, &y)?,
            subs(c, &get0(c, &r, &e), fx, &y)?,
            y,
        )),
        None => None,
    };
    Ok(Some(Matched::Lie(LieMatch {
        xi: xi.clone(),
        eta: eta.clone(),
        de,
    })))
}

/// `LieGroup._get_general_solution`.
pub fn lie_group_solution(p: &OdeProblem, m: &Matched) -> Result<Vec<Expr>> {
    let c = &p.c;
    let Matched::Lie(lm) = m else { unreachable!() };
    let df = p.df(1)?;
    // The Lie method works on regular charts of the first-order field.
    // Isolating the derivative here is local, not a public algebraic solve.
    let chart = SolveFlags {
        generic_affine: true,
        ..SolveFlags::default()
    };
    let eqsol = solve_for(c, &p.eq, &df, chart)?;
    let mut desols = vec![];
    let mut de = lm.de.clone();
    for s in &eqsol {
        // `match.pop('y')`: only the first solution uses the match
        let this = de.take();
        if let Some(sol) = ode_lie_group(c, s, &p.func, lm, this)? {
            desols.extend(sol);
        }
    }
    if desols.is_empty() {
        return not_impl(format!(
            "The given ODE {} cannot be solved by the lie group method",
            sstr(&p.eq)
        ));
    }
    Ok(desols)
}

fn xi_eta_heads() -> Result<(FunctionHead, FunctionHead)> {
    Ok((
        FunctionHead::undefined("xi", &[])?,
        FunctionHead::undefined("eta", &[])?,
    ))
}

/// The work of one heuristic. Most equations have no symmetry that it finds,
/// and with the roots of a cubic the polynomials that say so get huge.
const HEURISTIC_WORK: u64 = 5_000_000;

/// `_ode_lie_group(s, func, order, match)`.
fn ode_lie_group(
    c: &Context,
    s: &Expr,
    func: &Expr,
    lm: &LieMatch,
    de: Option<(Expr, Expr, Expr)>,
) -> Result<Option<Vec<Expr>>> {
    let x = &func.args()[0];
    let df = diff(c, func, x)?;
    let (h, y) = match de {
        Some((d, e, y)) => (neg(c, &simplify(c, &div(c, &d, &e))?), y),
        None => {
            let y = dummy(c, "y");
            (subs(c, s, func, &y)?, y)
        }
    };
    let mut heuristics: Vec<&str> = LIE_HEURISTICS.to_vec();
    let mut inf: Vec<Inf> = vec![];
    if let (Some(xis), Some(etas)) = (&lm.xi, &lm.eta) {
        inf = vec![(xis.clone(), etas.clone())];
        let ode = eq(c, &df, s)?;
        let chk = checkinfsol(c, &ode, &inf, Some(func), Some(1))?;
        if chk.first().is_some_and(|(b, _)| *b) {
            heuristics.insert(0, "user_defined");
        }
    }
    let ode = eq(c, &df, s)?;
    for heuristic in heuristics {
        let found = bela_par::work::limited(HEURISTIC_WORK, || {
            try_heuristic(c, &ode, heuristic, func, &h, &y, &inf)
        });
        let Some((found, _)) = found else {
            // Cut short, so it says nothing.
            let _ = crate::build::take_pending_error();
            crate::interrupt::check_work()?;
            continue;
        };
        if let Some(sol) = found?
            && !sol.is_empty()
        {
            return Ok(Some(sol));
        }
    }
    Ok(None)
}

/// `_lie_group_remove(coords)`: drop the arbitrary functions of a
/// `pdsolve` solution.
fn lie_group_remove(c: &Context, coords: &Expr) -> Result<Expr> {
    if is_applied_undef(coords) {
        return Ok(coords.args()[0].clone());
    }
    match coords.node() {
        Node::Add(_) => {
            let mut r = coords.clone();
            for f in applied_undefs(coords) {
                r = subs(c, &r, &f, &c.zero())?;
            }
            Ok(r)
        }
        Node::Pow([b, e]) => {
            let b = lie_group_remove(c, b)?;
            let e = lie_group_remove(c, e)?;
            Ok(pow(c, &b, &e))
        }
        Node::Mul(_) => {
            let parts = args(coords)
                .iter()
                .map(|a| lie_group_remove(c, a))
                .collect::<Result<Vec<_>>>()?;
            Ok(mul(c, parts))
        }
        _ => Ok(coords.clone()),
    }
}

fn pdsolve_rhs(c: &Context, eq_: &Expr, fxy: &Expr) -> Result<Expr> {
    let solvefun = FunctionHead::undefined("F", &[])?;
    match pdsolve(c, eq_, Some(fxy), "default", &solvefun)? {
        PdsolveOut::Sol(s) => Ok(rhs(&s)),
        PdsolveOut::All(_) => unreachable!(),
    }
}

/// `_ode_lie_group_try_heuristic(eq, heuristic, func, match, inf)`.
fn try_heuristic(
    c: &Context,
    ode: &Expr,
    heuristic: &str,
    func: &Expr,
    h: &Expr,
    y: &Expr,
    inf0: &[Inf],
) -> Result<Option<Vec<Expr>>> {
    let f = head(func).unwrap();
    let x = &func.args()[0];
    let mut tempsol = vec![];
    let inf: Vec<Inf> = if inf0.is_empty() {
        match infinitesimals(c, ode, Some(func), Some(1), heuristic, Some((h, y))) {
            Ok(v) => v,
            Err(Error::InvalidArgument(_)) => return Ok(None),
            Err(e) => return Err(e),
        }
    } else {
        inf0.to_vec()
    };
    let fxy = apply(c, &f, &[x.clone(), y.clone()])?;
    let c1 = symbol(c, "C1");
    for (xi0, eta0) in &inf {
        let xiinf = subs(c, xi0, func, y)?;
        let etainf = subs(c, eta0, func, y)?;
        let slope = simplify(c, &div(c, &etainf, &xiinf))?;
        if slope == *h || simplify(c, &sub(c, &slope, h))?.is_zero() {
            // Moves every solution along itself: its invariants would be the
            // solutions of the same equation.
            continue;
        }
        let rpde = a2(
            c,
            &m2(c, &diff(c, &fxy, x)?, &xiinf),
            &m2(c, &diff(c, &fxy, y)?, &etainf),
        );
        let r = pdsolve_rhs(c, &rpde, &fxy)?;
        let s = pdsolve_rhs(c, &sub(c, &rpde, &c.one()), &fxy)?;
        let rcoord = lie_group_remove(c, &r)?;
        let scoord = lie_group_remove(c, &s)?;
        let rd = dummy(c, "r");
        let sd = dummy(c, "s");
        let sys = vec![sub(c, &rd, &rcoord), sub(c, &sd, &scoord)];
        let flags = SolveFlags {
            dict: true,
            ..SolveFlags::default()
        };
        let sol = match c.solve(sys, false, vec![x.clone(), y.clone()], true, flags) {
            Ok(SolveOutput::Dicts(ds)) => ds,
            Ok(SolveOutput::Dict(d)) => vec![d],
            Ok(_) => vec![],
            Err(Error::NotImplemented(_)) => continue,
            Err(e) => return Err(e),
        };
        let Some(sol) = sol.into_iter().next() else {
            continue;
        };
        let look = |k: &Expr| {
            sol.iter()
                .find(|(a, _)| a == k)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(sstr(k)))
        };
        let xsub = look(x)?;
        let ysub = look(y)?;
        let num = simplify(
            c,
            &a2(c, &diff(c, &scoord, x)?, &m2(c, &diff(c, &scoord, y)?, h)),
        )?;
        let denom = simplify(
            c,
            &a2(c, &diff(c, &rcoord, x)?, &m2(c, &diff(c, &rcoord, y)?, h)),
        )?;
        if !num.is_zero() && !denom.is_zero() {
            let diffeq = simplify(
                c,
                &subs_seq(
                    c,
                    &div(c, &num, &denom),
                    &[(x.clone(), xsub), (y.clone(), ysub)],
                )?,
            )?;
            let Some(sep) = separatevars_dict(c, &diffeq, &[rd.clone(), sd.clone()])? else {
                continue;
            };
            let deq = add(
                c,
                vec![
                    integrate(c, &powi(c, &sep[1], -1), &sd)?,
                    c1.clone(),
                    neg(c, &integrate(c, &m2(c, &sep[2], &sep[0]), &rd)?),
                ],
            );
            let deq = subs_seq(
                c,
                &deq,
                &[(rd.clone(), rcoord.clone()), (sd.clone(), scoord.clone())],
            )?;
            // Invert the local first integral on regular branches of the
            // chart; f expressed as a quotient is understood on its domain.
            let chart = SolveFlags {
                generic_affine: true,
                ..SolveFlags::default()
            };
            match solve_list(c, &deq, y, chart) {
                Ok(sdeq) => {
                    let fx = apply(c, &f, std::slice::from_ref(x))?;
                    return Ok(Some(
                        sdeq.iter()
                            .map(|s| eq(c, &fx, s))
                            .collect::<Result<Vec<_>>>()?,
                    ));
                }
                Err(Error::NotImplemented(_)) => tempsol.push(deq),
                Err(e) => return Err(e),
            }
        } else if !denom.is_zero() {
            let along = sub(c, &scoord, &c1);
            let Some(v) = solve_for(c, &along, y, SolveFlags::default())?
                .into_iter()
                .next()
            else {
                tempsol.push(along);
                continue;
            };
            return Ok(Some(vec![eq(
                c,
                &apply(c, &f, std::slice::from_ref(x))?,
                &v,
            )?]));
        } else if !num.is_zero() {
            let along = sub(c, &rcoord, &c1);
            let Some(v) = solve_for(c, &along, y, SolveFlags::default())?
                .into_iter()
                .next()
            else {
                tempsol.push(along);
                continue;
            };
            return Ok(Some(vec![eq(
                c,
                &apply(c, &f, std::slice::from_ref(x))?,
                &v,
            )?]));
        }
    }
    if !tempsol.is_empty() {
        let fx = apply(c, &f, std::slice::from_ref(x))?;
        return Ok(Some(
            tempsol
                .iter()
                .map(|s| eq(c, &subs(c, s, y, &fx)?, &c.zero()))
                .collect::<Result<Vec<_>>>()?,
        ));
    }
    Ok(None)
}

fn first(v: Vec<Expr>) -> Result<Expr> {
    v.into_iter()
        .next()
        .ok_or_else(|| Error::Index("list index out of range".into()))
}

/// The data the heuristics use.
struct LieData {
    h: Expr,
    hx: Expr,
    hy: Expr,
    hinv: Expr,
    y: Expr,
    func: Expr,
    x: Expr,
}

/// `infinitesimals(eq, func, order, hint, match)`: the pairs `(xi, eta)`.
pub fn infinitesimals(
    c: &Context,
    eq_: &Expr,
    func: Option<&Expr>,
    order: Option<usize>,
    hint: &str,
    hm: Option<(&Expr, &Expr)>,
) -> Result<Vec<Inf>> {
    let mut eq_ = if is_eq(eq_) {
        sub(c, &lhs(eq_), &rhs(eq_))
    } else {
        eq_.clone()
    };
    let func = match func {
        Some(f) => f.clone(),
        None => {
            let (e, f) = preprocess(c, &eq_, None)?;
            eq_ = e;
            f
        }
    };
    if func.args().len() != 1 {
        return value_err("ODE's have only one independent variable");
    }
    let x = func.args()[0].clone();
    let order = order.unwrap_or_else(|| ode_order(&eq_, &func));
    if order != 1 {
        return not_impl("Infinitesimals for only first order ODE's have been implemented");
    }
    let df = diff(c, &func, &x)?;
    let (h, y) = match hm {
        Some((h, y)) => (h.clone(), y.clone()),
        None => {
            let a = wild(c, "a", std::slice::from_ref(&df))?;
            let b = wild(c, "b", std::slice::from_ref(&df))?;
            let col = collect(c, &expand(c, &eq_)?, std::slice::from_ref(&df), None)?;
            let h = match mtch(c, &col, &a2(c, &m2(c, &a, &df), &b))? {
                Some(m) => neg(
                    c,
                    &simplify(c, &div(c, &get0(c, &m, &b), &get0(c, &m, &a)))?,
                ),
                None => match solve_list(c, &eq_, &df, unchecked(&eq_, &func)) {
                    Ok(v) => first(v)?,
                    Err(Error::NotImplemented(_)) => {
                        return not_impl(
                            "Infinitesimals for the first order ODE could not be found",
                        );
                    }
                    Err(e) => return Err(e),
                },
            };
            let y = dummy(c, "y");
            (subs(c, &h, &func, &y)?, y)
        }
    };
    let u = dummy(c, "u");
    let hx = diff(c, &h, &x)?;
    let hy = diff(c, &h, &y)?;
    let hinv = subs(
        c,
        &subs_seq(
            c,
            &powi(c, &h, -1),
            &[(x.clone(), u.clone()), (y.clone(), x.clone())],
        )?,
        &u,
        &y,
    )?;
    let d = LieData {
        h,
        hx,
        hy,
        hinv,
        y,
        func: func.clone(),
        x,
    };
    if hint == "all" {
        let mut xieta: Vec<Inf> = vec![];
        for heur in LIE_HEURISTICS {
            if let Some(list) = heuristic(c, &d, heur, true)? {
                for i in list {
                    if !xieta.contains(&i) {
                        xieta.push(i);
                    }
                }
            }
        }
        if xieta.is_empty() {
            return not_impl("Infinitesimals could not be found for the given ODE");
        }
        return Ok(xieta);
    }
    if hint == "default" {
        for heur in LIE_HEURISTICS {
            if let Some(list) = heuristic(c, &d, heur, false)? {
                if !list.is_empty() {
                    return Ok(list);
                }
            }
        }
        return not_impl("Infinitesimals could not be found for the given ODE");
    }
    if !LIE_HEURISTICS.contains(&hint) {
        return value_err(format!("Heuristic not recognized: {hint}"));
    }
    match heuristic(c, &d, hint, true)? {
        Some(l) if !l.is_empty() => Ok(l),
        _ => value_err("Infinitesimals could not be found using the given heuristic"),
    }
}

fn heuristic(c: &Context, d: &LieData, name: &str, comp: bool) -> Result<Option<Vec<Inf>>> {
    match name {
        "abaco1_simple" => abaco1_simple(c, d, comp),
        "abaco1_product" => abaco1_product(c, d, comp),
        "abaco2_similar" => abaco2_similar(c, d),
        "abaco2_unique_unknown" => abaco2_unique_unknown(c, d),
        "abaco2_unique_general" => abaco2_unique_general(c, d),
        "linear" => linear(c, d),
        "function_sum" => function_sum(c, d, comp),
        "bivariate" => bivariate(c, d),
        "chi" => chi(c, d),
        _ => Ok(None),
    }
}

/// `integrate(f, x)`, `None` on `NotImplementedError`.
fn try_integrate(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    match integrate(c, f, x) {
        Ok(e) => Ok(Some(e)),
        Err(Error::NotImplemented(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn push_inf(xieta: &mut Vec<Inf>, inf: Inf) {
    if !xieta.contains(&inf) {
        xieta.push(inf);
    }
}

fn nonzero(e: &Expr) -> bool {
    !e.is_zero()
}

mod abaco1;
mod abaco2;
mod function_sum;
mod linear;
mod polynomial;
mod refute;

use abaco1::abaco1_product;
use abaco1::abaco1_simple;
use abaco2::abaco2_similar;
use abaco2::abaco2_unique_general;
use abaco2::abaco2_unique_unknown;
use function_sum::function_sum;
use linear::linear;
use polynomial::bivariate;
use polynomial::chi;

/// `checkinfsol(eq, infinitesimals, func, order)`: `(True, 0)` or
/// `(False, residual)` per pair.
pub fn checkinfsol(
    c: &Context,
    eq_: &Expr,
    infs: &[Inf],
    func: Option<&Expr>,
    order: Option<usize>,
) -> Result<Vec<(bool, Expr)>> {
    InfinitesimalCheck::prepare(c, eq_, func, order)?.check(c, infs)
}

/// A first-order ODE ready for infinitesimal verification. The shared
/// adapter can validate it before it reads any of the supplied pairs.
pub struct InfinitesimalCheck {
    equation: Expr,
    function: Expr,
}

impl InfinitesimalCheck {
    pub fn prepare(
        c: &Context,
        eq_: &Expr,
        func: Option<&Expr>,
        order: Option<usize>,
    ) -> Result<Self> {
        let mut eq_ = if is_eq(eq_) {
            sub(c, &lhs(eq_), &rhs(eq_))
        } else {
            eq_.clone()
        };
        let func = match func {
            Some(f) => f.clone(),
            None => {
                let (e, f) = preprocess(c, &eq_, None)?;
                eq_ = e;
                f
            }
        };
        if func.args().len() != 1 {
            return value_err("ODE's have only one independent variable");
        }
        let order = order.unwrap_or_else(|| ode_order(&eq_, &func));
        if order != 1 {
            return not_impl(
                "Lie groups solver has been implemented only for first order differential equations",
            );
        }
        Ok(Self {
            equation: eq_,
            function: func,
        })
    }

    pub fn function(&self) -> &Expr {
        &self.function
    }

    pub fn variable(&self) -> &Expr {
        &self.function.args()[0]
    }

    pub fn check(&self, c: &Context, infs: &[Inf]) -> Result<Vec<(bool, Expr)>> {
        let (eq_, func, x) = (&self.equation, self.function(), self.variable());
        let df = diff(c, func, x)?;
        let a = wild(c, "a", std::slice::from_ref(&df))?;
        let b = wild(c, "b", std::slice::from_ref(&df))?;
        let col = collect(c, &expand(c, eq_)?, std::slice::from_ref(&df), None)?;
        let h = match mtch(c, &col, &a2(c, &m2(c, &a, &df), &b))? {
            Some(m) => neg(
                c,
                &simplify(c, &div(c, &get0(c, &m, &b), &get0(c, &m, &a)))?,
            ),
            None => match solve_list(c, eq_, &df, unchecked(eq_, func)) {
                Ok(v) => first(v)?,
                Err(Error::NotImplemented(_)) => {
                    return not_impl("Infinitesimals for the first order ODE could not be found");
                }
                Err(e) => return Err(e),
            },
        };
        let y = dummy(c, "y");
        let h = subs(c, &h, func, &y)?;
        let (xih, etah) = xi_eta_heads()?;
        let xi = apply(c, &xih, &[x.clone(), y.clone()])?;
        let eta = apply(c, &etah, &[x.clone(), y.clone()])?;
        let pde = add(
            c,
            vec![
                diff(c, &eta, x)?,
                m2(c, &sub(c, &diff(c, &eta, &y)?, &diff(c, &xi, x)?), &h),
                neg(c, &m2(c, &diff(c, &xi, &y)?, &powi(c, &h, 2))),
                neg(c, &m2(c, &xi, &diff(c, &h, x)?)),
                neg(c, &m2(c, &eta, &diff(c, &h, &y)?)),
            ],
        );
        let mut out = vec![];
        for (sxi, seta) in infs {
            let tsol = [
                (xi.clone(), subs(c, sxi, func, &y)?),
                (eta.clone(), subs(c, seta, func, &y)?),
            ];
            let sol = simplify(c, &doit(c, &subs_dict(c, &pde, &tsol)?)?)?;
            if !sol.is_zero() {
                out.push((false, subs(c, &sol, &y, func)?));
            } else {
                out.push((true, c.zero()));
            }
        }
        Ok(out)
    }
}
