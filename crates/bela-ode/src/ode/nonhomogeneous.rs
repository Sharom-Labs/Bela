//! `sympy/solvers/ode/nonhomogeneous.py`: characteristic equations,
//! undetermined coefficients and variation of parameters for the linear
//! solvers.
use crate::prelude::SolveContext;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::RootofContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::problem::{LinearCoeffs, constant_exclusions, numbered_symbols};
use super::subscheck::sub_func_doit;
use super::util::*;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::matrix_data::DetMethod;
use crate::matrix_data::Matrix;
use crate::solve::SolveFlags;
use crate::solve::SolveOutput;
use crate::{Error, Result};
use bela_polytools::rootof::PolyArg;
use bela_polytools::roots::RootsOpts;

/// `(i, reroot, imroot)` of `collectterms`.
pub type CollectTerm = (usize, Expr, Expr);

/// The module-level `_test_term(coeff, func, order)`: whether `coeff` is
/// a Cauchy-Euler coefficient for that order.
pub fn test_term(c: &Context, coeff: &Expr, func: &Expr, order: usize) -> Result<bool> {
    let x = &func.args()[0];
    if coeff.is_zero() {
        return Ok(true);
    }
    if order == 0 {
        return Ok(!has_free(c, coeff, x));
    }
    match coeff.node() {
        Node::Mul(_) => {
            if has(coeff, func) {
                return Ok(false);
            }
            let xo = powi(c, x, order as i64);
            let mut others = coeff.args().iter().filter(|e| **e != xo);
            Ok(coeff.args().contains(&xo) && !others.any(|e| has_free(c, e, x)))
        }
        Node::Pow([b, e]) => Ok(b == x && *e == c.integer(order as i64)),
        _ => Ok(order == 1 && coeff == x),
    }
}

fn rootof(c: &Context, p: &bela_polytools::poly::Poly, k: usize) -> Result<Expr> {
    c.crootof_new(PolyArg::Poly(p), None, k as i64, true)
}

/// `_get_euler_characteristic_eq_sols(eq, func, match_obj)`: the general
/// solution and the fundamental solutions.
pub fn euler_characteristic_eq_sols(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    r: &LinearCoeffs,
) -> Result<(Expr, Vec<Expr>)> {
    let x = &func.args()[0];
    let symbol = dummy(c, "x");
    let mut chareq = c.zero();
    for (i, t) in r.terms.iter().enumerate() {
        let d = diffn(c, &pow(c, x, &symbol), x, i)?;
        chareq = a2(
            c,
            &chareq,
            &expand(c, &mul(c, vec![t.clone(), d, pow(c, x, &neg(c, &symbol))]))?,
        );
    }
    let poly = c.poly_new(&chareq, std::slice::from_ref(&symbol), None)?;
    let deg = c.poly_degree(&poly, 0).unwrap_or(0).max(0) as usize;
    let chareqroots = (0..deg)
        .map(|k| rootof(c, &poly, k))
        .collect::<Result<Vec<_>>>()?;
    let mut constants = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(eq)),
        deg * 2,
    );
    constants.reverse();
    let charroots = counter(&chareqroots);
    let mut collectterms: Vec<CollectTerm> = vec![];
    let mut gsol = c.zero();
    let ln = |e: &Expr| log(c, e);
    for (root, multiplicity) in &charroots {
        for i in 0..*multiplicity {
            let lni = powi(c, &ln(x)?, i as i64);
            if bela_polytools::rootof::is_rootof(root) {
                gsol = a2(
                    c,
                    &gsol,
                    &m2(c, &pow(c, x, root), &constants.pop().unwrap()),
                );
                if *multiplicity != 1 {
                    return value_err("Value should be 1");
                }
                collectterms.insert(0, (0, root.clone(), c.zero()));
            } else if crate::assume::facts(root).real() == Some(true)
                || (*multiplicity > 1 && crate::assume::facts(root).real().is_none())
                || !has_conjugate_partner(c, &charroots, root, *multiplicity)?
            {
                // A repeated unconstrained root need not belong to a conjugate
                // pair. Splitting it adds spurious modes and can make the
                // variation Wronskian vanish on the real parameter stratum.
                // Likewise a non-real root whose conjugate is not a root (a
                // first-order equation, complex coefficients) gives the single
                // mode x**root: the sin/cos form would claim two modes, one
                // of which does not solve the equation.
                gsol = a2(
                    c,
                    &gsol,
                    &mul(c, vec![lni, pow(c, x, root), constants.pop().unwrap()]),
                );
                collectterms.insert(0, (i, root.clone(), c.zero()));
            } else {
                let reroot = f1(c, Func::Re, root)?;
                let imroot = f1(c, Func::Im, root)?;
                let c1 = constants.pop().unwrap();
                let c2 = constants.pop().unwrap();
                let s = f1(c, Func::Sin, &m2(c, &f1(c, Func::Abs, &imroot)?, &ln(x)?))?;
                let co = f1(c, Func::Cos, &m2(c, &imroot, &ln(x)?))?;
                gsol = a2(
                    c,
                    &gsol,
                    &mul(
                        c,
                        vec![
                            lni,
                            pow(c, x, &reroot),
                            a2(c, &m2(c, &c1, &s), &m2(c, &c2, &co)),
                        ],
                    ),
                );
                collectterms.insert(0, (i, reroot, imroot));
            }
        }
    }
    let gsol = eq_(c, func, &gsol)?;
    let mut gensols: Vec<Expr> = vec![];
    for (i, reroot, imroot) in &collectterms {
        let lni = powi(c, &ln(x)?, *i as i64);
        if imroot.is_zero() {
            gensols.push(m2(c, &lni, &pow(c, x, reroot)));
        } else {
            let sin_form = mul(
                c,
                vec![
                    lni.clone(),
                    pow(c, x, reroot),
                    f1(c, Func::Sin, &m2(c, &f1(c, Func::Abs, imroot)?, &ln(x)?))?,
                ],
            );
            if gensols.contains(&sin_form) {
                gensols.push(mul(
                    c,
                    vec![
                        lni,
                        pow(c, x, reroot),
                        f1(c, Func::Cos, &m2(c, imroot, &ln(x)?))?,
                    ],
                ));
            } else {
                gensols.push(sin_form);
            }
        }
    }
    Ok((gsol, gensols))
}

/// Whether `conjugate(root)` is another characteristic root with the same
/// multiplicity, so that `root` and its partner together give the real
/// `x**re(root)*(C1*sin(|im(root)|*log(x)) + C2*cos(im(root)*log(x)))` modes.
fn has_conjugate_partner(
    c: &Context,
    charroots: &[(Expr, usize)],
    root: &Expr,
    multiplicity: usize,
) -> Result<bool> {
    let cj = f1(c, Func::Conjugate, root)?;
    if cj == *root {
        return Ok(false);
    }
    Ok(charroots
        .iter()
        .any(|(r, m)| *m == multiplicity && *r == cj))
}

fn eq_(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    eq(c, a, b)
}

/// `Counter(items)`: distinct items with their counts, in first-seen order.
fn counter(items: &[Expr]) -> Vec<(Expr, usize)> {
    let mut out: Vec<(Expr, usize)> = vec![];
    for i in items {
        match out.iter_mut().find(|(k, _)| k == i) {
            Some(e) => e.1 += 1,
            None => out.push((i.clone(), 1)),
        }
    }
    out
}

/// `wronskian(functions, var)` (Bareiss determinant).
pub fn wronskian(c: &Context, functions: &[Expr], var: &Expr) -> Result<Expr> {
    let n = functions.len();
    if n == 0 {
        return Ok(c.one());
    }
    let mut data = Vec::with_capacity(n * n);
    for f in functions {
        for j in 0..n {
            data.push(diffn(c, f, var, j)?);
        }
    }
    let m = Matrix::new(n, n, data);
    c.matrix_det(&m, DetMethod::Bareiss)
        .map_err(|e| Error::InvalidArgument(format!("{e:?}")))
}

/// `_solve_variation_of_parameters`.
#[allow(clippy::too_many_arguments)]
pub fn solve_variation_of_parameters(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    roots: &[Expr],
    homogen_sol: &Expr,
    order: usize,
    r: &LinearCoeffs,
    simplify_flag: bool,
) -> Result<Expr> {
    let x = &func.args()[0];
    let mut wr = wronskian(c, roots, x)?;
    if simplify_flag {
        wr = simplify(c, &wr)?;
        wr = c.trigsimp(&wr, "matching", false)?;
    }
    if wr.is_zero() {
        return not_impl(format!(
            "Cannot find {order} solutions to the homogeneous equation necessary to apply variation of parameters to {} (Wronskian == 0)",
            sstr(eq)
        ));
    }
    if roots.len() != order {
        return not_impl(format!(
            "Cannot find {order} solutions to the homogeneous equation necessary to apply variation of parameters to {} (number of terms != order)",
            sstr(eq)
        ));
    }
    let mut negoneterm = powi(c, &c.integer(-1), order as i64);
    let mut psol = c.zero();
    for i in roots {
        let others: Vec<Expr> = roots.iter().filter(|s| *s != i).cloned().collect();
        let w = wronskian(c, &others, x)?;
        let integrand = div(c, &m2(c, &w, &r.rhs), &wr);
        let term = mul(
            c,
            vec![
                negoneterm.clone(),
                integral(c, &integrand, x)?,
                i.clone(),
                powi(c, &r.terms[order], -1),
            ],
        );
        psol = a2(c, &psol, &term);
        negoneterm = neg(c, &negoneterm);
    }
    if simplify_flag {
        psol = simplify(c, &psol)?;
        psol = c.trigsimp(&psol, "matching", false)?;
    }
    eq_(c, func, &a2(c, &rhs(homogen_sol), &psol))
}

/// `_get_const_characteristic_eq_sols(r, func, order)`: the fundamental
/// solutions and the `collectterms`.
pub fn const_characteristic_eq_sols(
    c: &Context,
    r: &LinearCoeffs,
    func: &Expr,
    order: usize,
) -> Result<(Vec<Expr>, Vec<CollectTerm>)> {
    let x = &func.args()[0];
    let symbol = dummy(c, "x");
    let mut chareq = c.zero();
    for (i, t) in r.terms.iter().enumerate() {
        chareq = a2(c, &chareq, &m2(c, t, &powi(c, &symbol, i as i64)));
    }
    let poly = c.poly_new(&chareq, std::slice::from_ref(&symbol), None)?;
    let raw = c.roots_poly(&poly, RootsOpts::default(), true)?;
    let mut chareqroots = c.roots_multiple(&c.roots_merge(raw));
    if chareqroots.len() != order {
        let deg = c.poly_degree(&poly, 0).unwrap_or(0).max(0) as usize;
        chareqroots = (0..deg)
            .map(|k| rootof(c, &poly, k))
            .collect::<Result<Vec<_>>>()?;
    }
    let chareq_is_complex = !c
        .poly_all_coeffs(&poly)?
        .iter()
        .all(|i| crate::assume::facts(i).real() == Some(true));
    let mut charroots = counter(&chareqroots);
    let mut collectterms: Vec<CollectTerm> = vec![];
    let mut gensols = vec![];
    let mut conjugate_roots: Vec<Expr> = vec![];
    let has_atan2 = |e: &Expr| has_func(e, Func::Atan2);
    for root in &chareqroots {
        let Some(pos) = charroots.iter().position(|(k, _)| k == root) else {
            continue;
        };
        let multiplicity = charroots.remove(pos).1;
        for i in 0..multiplicity {
            let xi = powi(c, x, i as i64);
            if chareq_is_complex {
                gensols.push(m2(c, &xi, &exp(c, &m2(c, root, x))?));
                collectterms.insert(0, (i, root.clone(), c.zero()));
                continue;
            }
            let reroot = f1(c, Func::Re, root)?;
            let imroot = f1(c, Func::Im, root)?;
            if has_atan2(&imroot) && has_atan2(&reroot) {
                gensols.push(m2(c, &xi, &exp(c, &m2(c, root, x))?));
                collectterms.insert(0, (i, root.clone(), c.zero()));
            } else {
                if conjugate_roots.contains(root) {
                    collectterms.insert(0, (i, reroot, imroot));
                    continue;
                }
                if imroot.is_zero() {
                    gensols.push(m2(c, &xi, &exp(c, &m2(c, &reroot, x))?));
                    collectterms.insert(0, (i, reroot, c.zero()));
                    continue;
                }
                conjugate_roots.push(f1(c, Func::Conjugate, root)?);
                let e = exp(c, &m2(c, &reroot, x))?;
                gensols.push(mul(
                    c,
                    vec![
                        xi.clone(),
                        e.clone(),
                        f1(c, Func::Sin, &m2(c, &f1(c, Func::Abs, &imroot)?, x))?,
                    ],
                ));
                gensols.push(mul(c, vec![xi, e, f1(c, Func::Cos, &m2(c, &imroot, x))?]));
                collectterms.insert(0, (i, reroot, imroot));
            }
        }
    }
    Ok((gensols, collectterms))
}

/// `_get_simplified_sol([sol], func, collectterms)`.
pub fn simplified_sol(
    c: &Context,
    sol: &Expr,
    func: &Expr,
    mut collectterms: Vec<CollectTerm>,
) -> Result<Expr> {
    let x = &func.args()[0];
    // collectterms.sort(key=default_sort_key); collectterms.reverse()
    let key = |t: &CollectTerm| {
        (
            crate::order::sort_key(&c.integer(t.0 as i64)),
            crate::order::sort_key(&t.1),
            crate::order::sort_key(&t.2),
        )
    };
    collectterms.sort_by_key(|a| key(a));
    collectterms.reverse();
    let mut s = expand_mul(c, &rhs(sol));
    for (i, reroot, imroot) in &collectterms {
        let base = m2(c, &powi(c, x, *i as i64), &exp(c, &m2(c, reroot, x))?);
        let sf = m2(
            c,
            &base,
            &f1(c, Func::Sin, &m2(c, &f1(c, Func::Abs, imroot)?, x))?,
        );
        s = collect(c, &s, std::slice::from_ref(&sf), None)?;
        let cf = m2(c, &base, &f1(c, Func::Cos, &m2(c, imroot, x))?);
        s = collect(c, &s, std::slice::from_ref(&cf), None)?;
    }
    for (i, reroot, _) in &collectterms {
        let base = m2(c, &powi(c, x, *i as i64), &exp(c, &m2(c, reroot, x))?);
        s = collect(c, &s, std::slice::from_ref(&base), None)?;
    }
    let s = powsimp(c, &s);
    eq(c, func, &s)
}

/// The inner `_test_term(expr, x)` of `_undetermined_coefficients_match`.
fn undetermined_test_term(c: &Context, expr: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Result<bool> {
    if !has(expr, x) {
        return Ok(true);
    }
    let trig = |e: &Expr| has_func(e, Func::Sin) || has_func(e, Func::Cos);
    match expr.node() {
        Node::Add(_) => {
            for i in args(expr) {
                if !undetermined_test_term(c, &i, x, a, b)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Node::Mul(_) => {
            if trig(expr) {
                let mut foundtrig = false;
                for i in args(expr) {
                    if trig(&i) {
                        if foundtrig {
                            return Ok(false);
                        }
                        foundtrig = true;
                    }
                }
            }
            for i in args(expr) {
                if !undetermined_test_term(c, &i, x, a, b)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        _ if is_function(expr) => {
            let ok = matches!(
                expr.node(),
                Node::Func(
                    Func::Sin | Func::Cos | Func::Exp | Func::Sinh | Func::Cosh,
                    _
                )
            );
            if !ok {
                return Ok(false);
            }
            let pat = a2(c, &m2(c, a, x), b);
            Ok(mtch(c, &expr.args()[0], &pat)?.is_some_and(|m| !m.0.is_empty()))
        }
        Node::Pow([base, e]) => {
            if is_symbol(base)
                && is_integer_lit(e)
                && crate::assume::facts(e).nonnegative() == Some(true)
            {
                return Ok(true);
            }
            if crate::assume::is_number(base) {
                let pat = a2(c, &m2(c, a, x), b);
                return Ok(mtch(c, e, &pat)?.is_some_and(|m| !m.0.is_empty()));
            }
            Ok(crate::assume::is_number(expr))
        }
        _ => Ok(is_symbol(expr) || crate::assume::is_number(expr)),
    }
}

/// `_remove_coefficient(expr, x)`.
fn remove_coefficient(c: &Context, expr: &Expr, x: &Expr) -> Expr {
    let mut term = c.one();
    if is_mul(expr) {
        for i in args(expr) {
            if has(&i, x) {
                term = m2(c, &term, &i);
            }
        }
    } else if has(expr, x) {
        term = expr.clone();
    }
    term
}

fn set_add(set: &mut Vec<Expr>, e: Expr) {
    if !set.contains(&e) {
        set.push(e);
    }
}

fn set_union(a: &[Expr], b: &[Expr]) -> Vec<Expr> {
    let mut out = a.to_vec();
    for e in b {
        set_add(&mut out, e.clone());
    }
    out
}

/// `_get_trial_set(expr, x, exprs)`.
fn get_trial_set(c: &Context, expr: &Expr, x: &Expr, exprs: Vec<Expr>) -> Result<Vec<Expr>> {
    let mut exprs = exprs;
    let expr = expand_mul(c, expr);
    if is_add(&expr) {
        for term in args(&expr) {
            let rc = remove_coefficient(c, &term, x);
            if !exprs.contains(&rc) {
                set_add(&mut exprs, rc);
                let sub = get_trial_set(c, &term, x, exprs.clone())?;
                exprs = set_union(&exprs, &sub);
            }
        }
        Ok(exprs)
    } else {
        let term = remove_coefficient(c, &expr, x);
        let mut tmpset = set_union(&exprs, std::slice::from_ref(&term));
        let mut oldset: Vec<Expr> = vec![];
        let mut expr = expr;
        let same = |a: &[Expr], b: &[Expr]| a.len() == b.len() && a.iter().all(|e| b.contains(e));
        while !same(&tmpset, &oldset) {
            oldset = tmpset.clone();
            expr = diff(c, &expr, x)?;
            let term = remove_coefficient(c, &expr, x);
            if is_add(&term) {
                let sub = get_trial_set(c, &term, x, tmpset.clone())?;
                tmpset = set_union(&tmpset, &sub);
            } else {
                set_add(&mut tmpset, term);
            }
        }
        Ok(tmpset)
    }
}

/// `_undetermined_coefficients_match(expr, x, func, eq_homogeneous)`:
/// the trial set when `expr` suits the method (`retdict['test']`).
pub fn undetermined_coefficients_match(
    c: &Context,
    expr: &Expr,
    x: &Expr,
    homogeneous: Option<(&Expr, &Expr)>,
) -> Result<Option<Vec<Expr>>> {
    let a = wild(c, "a", std::slice::from_ref(x))?;
    let b = wild(c, "b", std::slice::from_ref(x))?;
    let expr = c.powsimp(
        expr,
        false,
        crate::build::power_options::Combine::Exp,
        false,
    );
    if !undetermined_test_term(c, &expr, x, &a, &b)? {
        return Ok(None);
    }
    let mut temp_set: Vec<Expr> = vec![];
    for i in add_args(c, &expr) {
        let mut act = get_trial_set(c, &i, x, vec![])?;
        if let Some((func, eq_h)) = homogeneous {
            if !eq_h.is_zero() {
                loop {
                    let mut any = false;
                    for ts in &act {
                        let s = expand(c, &sub_func_doit(c, eq_h, func, ts)?)?;
                        if crate::assume::facts(&s).zero() == Some(true) {
                            any = true;
                            break;
                        }
                    }
                    if !any {
                        break;
                    }
                    act = act.iter().map(|ts| m2(c, x, ts)).collect();
                }
            }
        }
        temp_set = set_union(&temp_set, &act);
    }
    Ok(Some(temp_set))
}

/// `_solve_undetermined_coefficients(eq, func, order, match, trialset)`.
pub fn solve_undetermined_coefficients(
    c: &Context,
    eq: &Expr,
    func: &Expr,
    order: usize,
    gensols: &[Expr],
    gsol: &Expr,
    trialset: &[Expr],
) -> Result<Expr> {
    let x = &func.args()[0];
    if gensols.len() != order {
        return not_impl(format!(
            "Cannot find {order} solutions to the homogeneous equation necessary to apply undetermined coefficients to {} (number of terms != order)",
            sstr(eq)
        ));
    }
    let mut coefflist = vec![];
    let mut trialfunc = c.zero();
    for (k, i) in trialset.iter().enumerate() {
        let a = c.dummy(Some(&format!("a{k}")), &[], None)?;
        trialfunc = a2(c, &trialfunc, &m2(c, &a, i));
        coefflist.push(a);
    }
    let eqs = sub_func_doit(c, eq, func, &trialfunc)?;
    let mut coeffsdict: Vec<(Expr, Expr)> =
        trialset.iter().map(|t| (t.clone(), c.zero())).collect();
    let eqs = mexpand(c, &eqs);
    let fail = || {
        not_impl(format!(
            "Could not solve `{}` using the method of undetermined coefficients (unable to solve for coefficients).",
            sstr(eq)
        ))
    };
    for i in add_args(c, &eqs) {
        let Some(s) = separatevars_dict(c, &i, std::slice::from_ref(x))? else {
            return fail();
        };
        let (sx, scoeff) = (s[0].clone(), s[1].clone());
        match coeffsdict.iter_mut().find(|(k, _)| *k == sx) {
            Some(e) => e.1 = a2(c, &e.1, &scoeff),
            None => coeffsdict.push((sx, scoeff)),
        }
    }
    let values: Vec<Expr> = coeffsdict.into_iter().map(|(_, v)| v).collect();
    let coeffvals = match c.solve(values, false, coefflist, true, SolveFlags::default()) {
        Ok(SolveOutput::Dict(d)) if !d.is_empty() => d,
        Ok(SolveOutput::Dicts(mut ds)) if !ds.is_empty() => ds.remove(0),
        Ok(_) => return fail(),
        Err(e) => return Err(e),
    };
    let psol = subs_dict(c, &trialfunc, &coeffvals)?;
    eq_(c, func, &a2(c, &rhs(gsol), &psol))
}

#[allow(dead_code)]
fn is_order(e: &Expr) -> bool {
    is_kind(e, Compound::Order)
}
