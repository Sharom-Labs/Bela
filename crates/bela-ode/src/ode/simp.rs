//! Simplifying ODE solutions: `odesimp`, `ode_sol_simplicity`,
//! `_handle_Integral` and `_remove_redundant_solutions` (from
//! `sympy/solvers/ode/ode.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::constants::{constant_renumber, constantsimp};
use super::problem::{constant_exclusions, numbered_symbols};
use super::util::*;
use crate::checksol::CheckOpts;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::hash::ExprSet;
use crate::solve::SolveFlags;
use crate::solve::SolveOutput;
use crate::{Error, Result};

/// `_handle_Integral(expr, func, hint)`: evaluate the integrals unless the
/// hint asks for them unevaluated.
pub fn handle_integral(c: &Context, expr: &Expr, hint: &str) -> Result<Expr> {
    if matches!(
        hint,
        "nth_linear_constant_coeff_homogeneous" | "2nd_linear_airy" | "2nd_linear_kovacic"
    ) || hint.ends_with("_Integral")
    {
        Ok(expr.clone())
    } else {
        doit(c, &same_primitives(c, expr)?)
    }
}

/// `expr` with one primitive for an integral that occurs inside another one
/// and, up to a constant factor, also outside of it, as in
/// `(C1 + Integral(q*exp(Integral(p))))/exp(Integral(p))`. Evaluated
/// separately the two can differ by a constant, and then the formula doesn't
/// solve the equation.
fn same_primitives(c: &Context, expr: &Expr) -> Result<Expr> {
    let integrals = |e: &Expr| atoms_where(e, |n| is_kind(n, Compound::Integral));
    let (around, inner): (Vec<_>, Vec<_>) = integrals(expr)
        .into_iter()
        .partition(|e| has_integral(&e.args()[0]));
    if around.is_empty() {
        return Ok(expr.clone());
    }
    let without: Vec<_> = around.iter().map(|e| (e.clone(), c.zero())).collect();
    let outside = integrals(&xreplace(expr, &without)?);
    let mut known = vec![];
    for i in inner.iter().filter(|i| around.iter().any(|e| has(e, i))) {
        for o in outside.iter().filter(|o| o.args()[1..] == i.args()[1..]) {
            let ratio = if o == i {
                c.one()
            } else {
                cancel(c, &div(c, &i.args()[0], &o.args()[0]))?
            };
            if i.args()[1..].iter().any(|l| has(&ratio, &l.args()[0])) {
                continue;
            }
            let value = doit(c, o)?;
            if !has_integral(&value) {
                let value = atanh_as_logarithms(c, &expand_mul(c, &m2(c, &ratio, &value)))?;
                known.push((i.clone(), value));
            }
            break;
        }
    }
    if known.is_empty() {
        return Ok(expr.clone());
    }
    let around = around
        .into_iter()
        .map(|e| Ok((e.clone(), xreplace(&e, &known)?)))
        .collect::<Result<Vec<_>>>()?;
    xreplace(expr, &around)
}

/// `atanh(u)` written as `(log(1 + u) - log(1 - u))/2`, its definition: the
/// exponential of it has roots only, which can be integrated more often.
fn atanh_as_logarithms(c: &Context, e: &Expr) -> Result<Expr> {
    let logarithms = atoms_where(e, |n| is_func(n, Func::Atanh))
        .into_iter()
        .map(|n| {
            let u = &n.args()[0];
            let (above, below) = (a2(c, &c.one(), u), sub(c, &c.one(), u));
            let half = |e: &Expr| -> Result<Expr> { Ok(m2(c, &c.half(), &log(c, e)?)) };
            Ok((n.clone(), sub(c, &half(&above)?, &half(&below)?)))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(expand_mul(c, &xreplace(e, &logarithms)?))
}

/// `solve(eq, func, **flags)` as a list (`NotImplementedError` raised).
fn solve_func(c: &Context, eq: &Expr, func: &Expr, flags: SolveFlags) -> Result<Vec<Expr>> {
    solve_list(c, eq, func, flags)
}

/// `odesimp(ode, eq, func, hint)`: the solutions, simplified and solved
/// for `func` when possible (one solution unless a list was needed).
pub fn odesimp(c: &Context, ode: &Expr, eq: &Expr, func: &Expr, hint: &str) -> Result<Vec<Expr>> {
    // `x = func.args[0]`
    if func.args().is_empty() {
        return Err(Error::Index("tuple index out of range".into()));
    }
    let c1 = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(eq)),
        1,
    )
    .pop()
    .unwrap();
    let ode_free = free(c, ode);
    let constants: ExprSet = free(c, eq)
        .into_iter()
        .filter(|s| !ode_free.contains(s))
        .collect();
    let mut eq = handle_integral(c, eq, hint)?;
    if hint.starts_with("nth_linear_euler_eq_nonhomogeneous") {
        eq = simplify(c, &eq)?;
    }
    if !is_eq(&eq) {
        return Err(Error::Type("eq should be an instance of Equality".into()));
    }
    // xreplace the constants by nonzero Dummies and back
    let mut sorted: Vec<Expr> = constants.iter().cloned().collect();
    crate::order::ordered(&mut sorted);
    let mut fwd = vec![];
    for i in &sorted {
        let d = c.dummy(None, &[(crate::assume::Fact::Nonzero, true)], None)?;
        fwd.push((i.clone(), d));
    }
    let back: Vec<(Expr, Expr)> = fwd.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
    eq = xreplace(&xreplace(&eq, &fwd)?, &back)?;
    eq = constantsimp(c, &eq, &constants)?;
    // A constant-only `ode` makes every symbol of `eq` a constant, and
    // `constantsimp` can collapse the equation to one (`eq.rhs` is then
    // SymPy's AttributeError).
    if !is_eq(&eq) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'rhs'",
            crate::order::class_name(&eq)
        )));
    }
    let mut eqs: Vec<Expr>;
    let mut was_list = false;
    if rhs(&eq) == *func && !has(&lhs(&eq), func) {
        eq = super::util::eq(c, &rhs(&eq), &lhs(&eq))?;
        was_list = true;
    }
    if was_list {
        return Err(Error::Attribute(
            "'list' object has no attribute 'lhs'".into(),
        ));
    }
    if lhs(&eq) == *func && !has(&rhs(&eq), func) {
        eqs = vec![eq];
    } else {
        let floats = !atoms_where(&eq, is_float_lit).is_empty();
        let flags = SolveFlags {
            force: Some(true),
            rational: if floats { Some(false) } else { None },
            ..SolveFlags::default()
        };
        eqs = match solve_func(c, &eq, func, flags) {
            Ok(sols) if !sols.is_empty() => {
                let x = &func.args()[0];
                let f = head(func).unwrap();
                let fx = apply(c, &f, std::slice::from_ref(x))?;
                let mut out = vec![];
                for t in sols {
                    let (_, denom) = numer_denom(c, &t);
                    let t2 = if is_add(&denom) {
                        t
                    } else {
                        powsimp_exp_deep(c, &expand(c, &t)?)
                    };
                    out.push(super::util::eq(c, &fx, &t2)?);
                }
                out
            }
            Ok(_) | Err(Error::NotImplemented(_)) | Err(Error::Polynomial(_)) => vec![eq],
            Err(e) => return Err(e),
        };
        if hint.starts_with("1st_homogeneous_coeff") {
            for e in eqs.iter_mut() {
                let mut newi = c.logcombine(e, true);
                if is_eq(&newi) {
                    let l = lhs(&newi);
                    if is_func(&l, Func::Log) && rhs(&newi).is_zero() {
                        newi = super::util::eq(c, &div(c, &l.args()[0], &c1), &c1)?;
                    }
                }
                *e = newi;
            }
        }
    }
    let mut out = vec![];
    for e in eqs {
        let e = constantsimp(c, &e, &constants)?;
        out.push(constant_renumber(c, &e, Some(&ode_free), None)?);
    }
    Ok(out)
}

/// The score of `ode_sol_simplicity`: lower is simpler; `oo` as `i64::MAX`.
pub const OO: i64 = i64::MAX;

/// `ode_sol_simplicity(sol, func, trysolving)`; a one-element list stands
/// for a single solution.
pub fn ode_sol_simplicity(c: &Context, sol: &[Expr], func: &Expr, trysolving: bool) -> Result<i64> {
    if sol.len() == 1 {
        return single_simplicity(c, &sol[0], func, trysolving);
    }
    for s in sol {
        if single_simplicity(c, s, func, trysolving)? == OO {
            return Ok(OO);
        }
    }
    Ok(list_str(sol).chars().count() as i64)
}

/// `str(list_of_exprs)`.
pub fn list_str(sol: &[Expr]) -> String {
    format!("[{}]", sol.iter().map(sstr).collect::<Vec<_>>().join(", "))
}

fn single_simplicity(c: &Context, sol: &Expr, func: &Expr, trysolving: bool) -> Result<i64> {
    if has_integral(sol) {
        return Ok(OO);
    }
    // `sol.lhs`/`sol.rhs`: any relational (`0 < f(x)` too).
    let relational = matches!(
        sol.node(),
        Node::Compound(
            crate::Compound::Equality
                | crate::Compound::Unequality
                | crate::Compound::StrictLessThan
                | crate::Compound::LessThan
                | crate::Compound::StrictGreaterThan
                | crate::Compound::GreaterThan,
            _
        )
    );
    if relational {
        let (l, r) = (lhs(sol), rhs(sol));
        if (l == *func && !has(&r, func)) || (r == *func && !has(&l, func)) {
            return Ok(-2);
        }
    }
    if trysolving {
        match solve_func(c, sol, func, SolveFlags::default()) {
            Ok(s) if !s.is_empty() => return Ok(-1),
            Ok(_) | Err(Error::NotImplemented(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(sstr(sol).chars().count() as i64)
}

/// `_remove_redundant_solutions(eq, solns, order, var)`.
pub fn remove_redundant_solutions(
    c: &Context,
    eq: &Expr,
    solns: Vec<Expr>,
    order: usize,
    var: &Expr,
) -> Result<Vec<Expr>> {
    let mut unique: Vec<Expr> = vec![];
    'outer: for s1 in solns {
        for s2 in unique.clone() {
            if s1 == s2 {
                continue 'outer;
            }
            bela_core::interrupt::check_work()?;
            if within(|| is_special_case_of(c, &s1, &s2, eq, order, var))? {
                continue 'outer;
            } else if within(|| is_special_case_of(c, &s2, &s1, eq, order, var))? {
                unique.retain(|u| *u != s2);
            }
        }
        unique.push(s1);
    }
    Ok(unique)
}

/// The work to find the constants with which one solution is another. Two
/// solutions of which one may be redundant are both right.
const REDUNDANCY: u64 = 100_000;

fn within(f: impl FnOnce() -> Result<bool>) -> Result<bool> {
    let (found, used) = bela_par::work::limited(REDUNDANCY, f);
    if used.is_none() {
        let _ = crate::build::take_pending_error();
        return Ok(false);
    }
    found
}

/// Identify explicit principal square-root branches without squaring away
/// the choice of sign. Their real parts lie in opposite closed half-planes.
fn signed_sqrt<'a>(c: &Context, e: &'a Expr) -> Option<(bool, &'a Expr)> {
    let (negative, power) = match e.node() {
        Node::Mul(factors) if factors.len() == 2 && factors[0] == c.int(-1) => (true, &factors[1]),
        _ => (false, e),
    };
    match power.node() {
        Node::Pow([base, exp]) if *exp == c.half() => Some((negative, base)),
        _ => None,
    }
}

/// Refute specialization when the target family stays in a closed
/// half-plane relative to a center independent of its arbitrary constants.
/// A principal sqrt has nonnegative real part even for complex parameters.
/// To avoid discarding a potentially equivalent family, require a certified
/// strict counterexample from the source on the other side of the center.
fn refutes_radical_half_plane(
    c: &Context,
    source: &Expr,
    target: &Expr,
    constants: &[Expr],
) -> bool {
    use crate::assume::{Fact, ask};
    let Node::Add(terms) = target.node() else {
        return false;
    };
    let depends = |e: &Expr| constants.iter().any(|constant| has(e, constant));
    let mut center = Vec::new();
    let mut negative = None;
    for term in terms {
        if !depends(term) {
            center.push(term.clone());
            continue;
        }
        let factors = match term.node() {
            Node::Mul(factors) => factors.as_ref(),
            _ => std::slice::from_ref(term),
        };
        let mut has_root = false;
        let mut minus = false;
        for factor in factors {
            if matches!(factor.node(), Node::Pow([base, e]) if *e == c.half() && depends(base)) {
                if has_root {
                    return false;
                }
                has_root = true;
            } else if !depends(factor) && ask(factor, Fact::Positive) == Some(true) {
                continue;
            } else if !depends(factor) && ask(factor, Fact::Negative) == Some(true) {
                minus = !minus;
            } else {
                return false;
            }
        }
        if !has_root || negative.is_some_and(|n| n != minus) {
            return false;
        }
        negative = Some(minus);
    }
    let Some(negative) = negative else {
        return false;
    };
    let offset = sub(c, source, &add(c, center));
    let witness = if negative { offset } else { neg(c, &offset) };
    bela_result_checkers::has_positive_witness(&witness)
}

/// `_is_special_case_of(soln1, soln2, eq, order, var)`: whether `soln1`
/// is `soln2` for some values of its constants.
fn is_special_case_of(
    c: &Context,
    soln1: &Expr,
    soln2: &Expr,
    eq: &Expr,
    order: usize,
    var: &Expr,
) -> Result<bool> {
    if lhs(soln1) == lhs(soln2) {
        let (r1, r2) = (rhs(soln1), rhs(soln2));
        if let (Some((neg1, radicand)), Some((neg2, _))) =
            (signed_sqrt(c, &r1), signed_sqrt(c, &r2))
            && neg1 != neg2
            && bela_result_checkers::has_positive_witness(radicand)
        {
            return Ok(false);
        }
    }
    let mut s1 = sub(c, &rhs(soln1), &lhs(soln1));
    let mut s2 = sub(c, &rhs(soln2), &lhs(soln2));
    match (has_order(&s1), has_order(&s2)) {
        (true, true) => {
            let o1 = c.get_o(&s1);
            let o2 = c.get_o(&s2);
            if o1 == o2 {
                s1 = c.remove_o(&s1);
                s2 = c.remove_o(&s2);
            } else {
                return Ok(false);
            }
        }
        (true, false) | (false, true) => return Ok(false),
        _ => {}
    }
    let eqfree = free(c, eq);
    let mut constants1: Vec<Expr> = free(c, &s1)
        .into_iter()
        .filter(|s| !eqfree.contains(s))
        .collect();
    crate::order::ordered(&mut constants1);
    let mut constants2: Vec<Expr> = free(c, &s2)
        .into_iter()
        .filter(|s| !eqfree.contains(s))
        .collect();
    crate::order::ordered(&mut constants2);
    // Without arbitrary constants there is nothing to specialize. A
    // constant count alone is otherwise not a certificate: nonlinear
    // families can have parameters that occur only in combination.
    if constants2.is_empty() {
        return Ok(false);
    }
    if lhs(soln1) == lhs(soln2)
        && refutes_radical_half_plane(c, &rhs(soln1), &rhs(soln2), &constants2)
    {
        return Ok(false);
    }
    // Try a bounded set of bijective reparametrizations before a general
    // solve. Do not negate constants with sign or other domain assumptions.
    if constants1.len() == constants2.len()
        && constants1.len() <= 4
        && constants1.iter().chain(&constants2).all(|e| {
            matches!(e.node(), Node::Symbol(s) if s.given().is_empty()
                && s.custom_assumptions().is_empty() && s.subclass().is_none())
        })
    {
        for sign_mask in 0..(1 << constants1.len()) {
            let renaming = constants2
                .iter()
                .zip(&constants1)
                .enumerate()
                .map(|(i, (a, b))| {
                    let image = if sign_mask & (1 << i) == 0 {
                        b.clone()
                    } else {
                        neg(c, b)
                    };
                    (a.clone(), image)
                })
                .collect();
            if s1 == c.xreplace_one(&s2, &renaming) {
                return Ok(true);
            }
        }
    }
    let t = tuple(c, vec![s1.clone(), s2.clone()]);
    let news = numbered_symbols(c, "C", 1, &constant_exclusions(c, &[t]), constants1.len());
    for (old, new) in constants1.iter().zip(&news) {
        s1 = subs(c, &s1, old, new)?;
    }
    // If the arbitrary constants only contribute a constant offset to
    // the difference, no choice of them can remove a demonstrated change
    // with the independent variable. Cancel common terms before looking
    // for this structure (also removes a common dependent-function head).
    let delta = sub(c, &s1, &s2);
    let terms = match delta.node() {
        Node::Add(terms) => terms.as_ref(),
        _ => std::slice::from_ref(&delta),
    };
    let varying: Vec<_> = terms
        .iter()
        .filter(|term| has(term, var))
        .cloned()
        .collect();
    if !varying.is_empty()
        && !varying
            .iter()
            .any(|e| news.iter().chain(&constants2).any(|key| has(e, key)))
        && bela_result_checkers::refutes_constancy(&add(c, varying), std::slice::from_ref(var))
    {
        return Ok(false);
    }
    let mut l = s1;
    let mut r = s2;
    let mut eqns = vec![super::util::eq(c, &l, &r)?];
    for _ in 1..order {
        l = diff(c, &l, var)?;
        r = diff(c, &r, var)?;
        eqns.push(super::util::eq(c, &l, &r)?);
    }
    if eqns.iter().any(is_false) {
        return Ok(false);
    }
    let eqns: Vec<Expr> = eqns.into_iter().filter(|e| !is_true(e)).collect();
    // `solve([], ...)` finds no solutions.
    if eqns.is_empty() {
        return Ok(false);
    }
    let sols = match c.solve(
        eqns.clone(),
        false,
        constants2.clone(),
        false,
        SolveFlags::default(),
    ) {
        Ok(o) => o,
        Err(Error::NotImplemented(_)) => return Ok(false),
        Err(e) => return Err(e),
    };
    let dicts: Vec<Vec<(Expr, Expr)>> = match sols {
        SolveOutput::Dict(d) => vec![d],
        SolveOutput::Dicts(ds) => ds,
        SolveOutput::Tuples(ts) => ts
            .into_iter()
            .map(|t| constants2.iter().cloned().zip(t).collect())
            .collect(),
        SolveOutput::Exprs(v) if constants2.len() == 1 => v
            .into_iter()
            .map(|e| vec![(constants2[0].clone(), e)])
            .collect(),
        _ => vec![],
    };
    for d in &dicts {
        for e in &eqns {
            let f = sub(c, &rhs(e), &lhs(e));
            if c.checksol(
                &f,
                d,
                CheckOpts {
                    numerical: false,
                    force: false,
                    ..CheckOpts::default()
                },
            )? != Some(true)
            {
                return Ok(false);
            }
        }
    }
    for d in &dicts {
        if !d.iter().any(|(_, v)| has(v, var)) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[allow(dead_code)]
fn is_node_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_))
}
