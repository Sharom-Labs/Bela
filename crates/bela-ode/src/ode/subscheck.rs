//! `sympy/solvers/ode/subscheck.py`: substituting a solution into an ODE
//! (`sub_func_doit`) and checking solutions (`checkodesol`,
//! `checksysodesol`).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::deutils::{ode_order, preprocess};
use super::util::*;
use crate::build::expand::Hints;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::rewrite::Target;
use crate::solve::SolveFlags;
use crate::{Error, Result};

/// `sub_func_doit(eq, func, new)`: `eq` with `func` replaced by `new`,
/// the derivatives of `func` evaluated.
pub fn sub_func_doit(c: &Context, eq: &Expr, func: &Expr, new: &Expr) -> Result<Expr> {
    let mut reps = vec![(func.clone(), new.clone())];
    for d in derivatives(eq) {
        if d.args()[0] == *func {
            reps.push((d.clone(), diff_vc(c, new, &variable_count(&d))?));
        } else {
            let r = xreplace(&d, &[(func.clone(), new.clone())])?;
            let r = if is_derivative(&r) {
                derivative_doit_shallow(c, &r)?
            } else {
                r
            };
            reps.push((d.clone(), r));
        }
    }
    xreplace(eq, &reps)
}

/// Python truthiness of a check value: zero and `False` are false.
fn truthy(e: &Expr) -> bool {
    !(e.is_zero()
        || matches!(e.node(), Node::Special(Special::False))
        || (is_float_lit(e) && e.as_number().is_some_and(|n| n.is_zero())))
}

/// The result of `checkodesol` for one solution: `(passed, residual)`.
pub fn checkodesol_one(
    c: &Context,
    ode: &Expr,
    sol: &Expr,
    func: &Expr,
    order: Option<usize>,
    solve_for_func: bool,
) -> Result<CheckOut> {
    let ode = if is_eq(ode) {
        ode.clone()
    } else {
        eq(c, ode, &c.zero())?
    };
    if !is_eq(&ode) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'lhs'",
            sstr(&ode)
        )));
    }
    let mut sol = if is_eq(sol) {
        sol.clone()
    } else {
        eq(c, func, sol)?
    };
    if is_eq(&sol) && rhs(&sol) == *func {
        sol = eq(c, &rhs(&sol), &lhs(&sol))?;
    }
    let order = order.unwrap_or_else(|| ode_order(&ode, func));
    if !is_eq(&sol) {
        // `Eq(func, sol)` evaluated to a Boolean (`sol` is `func`).
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'lhs'",
            crate::order::class_name(&sol)
        )));
    }
    let solved = lhs(&sol) == *func && !has(&rhs(&sol), func);
    if solve_for_func && !solved {
        // A relation that can't be solved for the function is checked as it is.
        let r = solve_for(c, &sol, func, SolveFlags::default())?;
        if !r.is_empty() {
            let mut outs = vec![];
            for t in &r {
                let e = eq(c, func, t)?;
                outs.push(checkodesol_one(c, &ode, &e, func, Some(order), false)?);
            }
            if outs.len() == 1 {
                return Ok(outs.pop().unwrap());
            }
            return Ok(CheckOut::Many(outs));
        }
    }
    let x = &func.args()[0];
    if has_order(&sol) {
        let solrhs_full = rhs(&sol);
        let oterm = c.get_o(&solrhs_full).unwrap();
        let solrhs = c.remove_o(&solrhs_full);
        let oexpr = &oterm.args()[0];
        let sorder = match oexpr.node() {
            Node::Pow([_, e]) => e.clone(),
            _ => return Err(Error::InvalidArgument("AssertionError".into())),
        };
        let ode_diff = sub(c, &lhs(&ode), &rhs(&ode));
        let odesubs = expand(c, &doit(c, &subs(c, &ode_diff, func, &solrhs)?)?)?;
        let neworder = c.order(
            &powi_e(c, x, &sub(c, &sorder, &c.integer(order as i64))),
            None,
        )?;
        let odesubs = a2(c, &odesubs, &neworder);
        let residual = c.remove_o(&odesubs);
        return Ok(CheckOut::One(residual.is_zero(), residual));
    }
    let mut s: Expr = c.boolean(true);
    // `s = 0`: the residual is then Python's int 0
    let mut int_zero = false;
    let mut testnum = 0;
    while truthy(&s) {
        if testnum == 0 {
            let ode_diff = sub(c, &lhs(&ode), &rhs(&ode));
            if lhs(&sol) == *func {
                s = sub_func_doit(c, &ode_diff, func, &rhs(&sol))?;
                if super::residual::proves_zero(c, &s) {
                    return Ok(CheckOut::IntZero);
                }
                s = c.besselsimp(&s)?;
            } else {
                testnum += 1;
                continue;
            }
            let ss = simplify(c, &c.rewrite(&s, Target::Exp)?)?;
            if truthy(&ss) {
                let h = Hints {
                    force: true,
                    ..Hints::default()
                };
                s = c.expand_hints(&ss, &h)?;
            } else {
                s = c.zero();
                int_zero = true;
            }
            testnum += 1;
        } else if testnum == 1 {
            let trig = |e: &Expr| c.trigsimp(e, "matching", false);
            let d = sub(
                c,
                &diffn(c, &lhs(&sol), x, order)?,
                &diffn(c, &rhs(&sol), x, order)?,
            );
            let inner = add(
                c,
                vec![trig(&d)?, neg(c, &trig(&lhs(&ode))?), trig(&rhs(&ode))?],
            );
            s = simplify(c, &inner)?;
            testnum += 1;
        } else if testnum == 2 {
            let mut diffsols: Vec<Option<Expr>> = vec![None; order + 1];
            let (sl, sr) = (lhs(&sol), rhs(&sol));
            if sl == *func && !has(&sr, func) {
                diffsols[0] = Some(sr.clone());
            } else if sr == *func && !has(&sl, func) {
                diffsols[0] = Some(sl.clone());
            }
            let solexpr = sub(c, &sl, &sr);
            let mut bail = false;
            for i in 1..=order {
                if i == 1 {
                    let ds = diff(c, &solexpr, x)?;
                    match solve_list(c, &ds, &diffn(c, func, x, i)?, SolveFlags::default()) {
                        Ok(sdf) if !sdf.is_empty() => diffsols[i] = Some(sdf[0].clone()),
                        Ok(_) | Err(Error::NotImplemented(_)) => {
                            testnum += 1;
                            bail = true;
                            break;
                        }
                        Err(e) => return Err(e),
                    }
                } else {
                    let prev = diffsols[i - 1].clone().unwrap();
                    diffsols[i] = Some(diff(c, &prev, x)?);
                }
            }
            if bail {
                continue;
            }
            let (mut l, mut r) = (lhs(&ode), rhs(&ode));
            for i in (0..=order).rev() {
                if i == 0 && diffsols[0].is_none() {
                    break;
                }
                let di = diffsols[i].clone().unwrap();
                let fi = diffn(c, func, x, i)?;
                l = sub_func_doit(c, &l, &fi, &di)?;
                r = sub_func_doit(c, &r, &fi, &di)?;
                let ode_or_bool = simplify(c, &eq(c, &l, &r)?)?;
                if is_true(&ode_or_bool) || is_false(&ode_or_bool) {
                    if is_true(&ode_or_bool) {
                        l = c.zero();
                        r = c.zero();
                    }
                } else {
                    l = lhs(&ode_or_bool);
                    r = rhs(&ode_or_bool);
                }
            }
            let num = numer_denom(c, &sub(c, &l, &r)).0;
            let num = c.trigsimp(&num, "matching", false)?;
            let fd = dummy(c, "func");
            let num = subs(c, &num, func, &fd)?;
            // No `posify` here (SymPy has one): assuming every free symbol
            // positive makes residuals such as `-I*im(a)*x**re(a)` or
            // `x**2/2 - x*Abs(x)/2` vanish, so wrong solutions were reported
            // as verified. A residual that only vanishes under positivity is
            // not a proof, so it stays a nonzero residual.
            // Only a residual that simplifies to zero is a proof. Anything
            // else is reported as `(False, residual)`: numeric sampling could
            // only refute, and the residual is already reported as nonzero.
            let mut s1 = simplify(c, &num)?;
            if !s1.is_zero()
                && preorder(&s1).iter().any(|e| is_func(e, Func::Piecewise))
                && piecewise_residual_vanishes(c, &s1, &[])?
            {
                s1 = c.zero();
            }
            s = xreplace(&s1, &[(fd, func.clone())])?;
            testnum += 1;
        } else {
            break;
        }
    }
    if !truthy(&s) {
        if int_zero && s.is_zero() {
            return Ok(CheckOut::IntZero);
        }
        return Ok(CheckOut::One(true, s));
    }
    if matches!(s.node(), Node::Special(Special::True)) {
        return Err(Error::NotImplemented(format!(
            "Unable to test if {} is a solution to {}.",
            sstr(&sol),
            sstr(&ode)
        )));
    }
    Ok(CheckOut::One(false, s))
}

pub use bela_solvers::ode_contract::CheckOut;

/// Whether a (possibly nested) Piecewise residual is zero on every live arm.
///
/// Each arm is examined under its own condition and the negations of the
/// earlier conditions (`known`). Known equalities with a symbol side are
/// substituted (pointwise valid on that arm), so an inner `Ne(a, -b)` inside
/// the `Eq(a, -b)` branch becomes `False` and its arm is dead. An arm counts
/// as dead only when its condition reduces to `False`; every other arm must
/// simplify to zero. A proof, not a sample: no arm is skipped on a guess.
fn piecewise_residual_vanishes(c: &Context, e: &Expr, known: &[Expr]) -> Result<bool> {
    let e = apply_known_equalities(c, e, known)?;
    if e.is_zero() {
        return Ok(true);
    }
    let Node::Func(Func::Piecewise, arms) = e.node() else {
        if preorder(&e).iter().any(|n| is_func(n, Func::Piecewise)) {
            // A product is zero where one factor is and the rest are finite;
            // a Piecewise below any other head is not decided here.
            let Node::Mul(factors) = e.node() else {
                return Ok(false);
            };
            for (i, factor) in factors.iter().enumerate() {
                let finite = |(j, g): (usize, &Expr)| j == i || finite_everywhere(g);
                if factors.iter().enumerate().all(finite)
                    && piecewise_residual_vanishes(c, factor, known)?
                {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        return Ok(simplify(c, &e)?.is_zero());
    };
    let mut known = known.to_vec();
    for arm in arms.iter() {
        let (expr, cond) = (arm.args()[0].clone(), arm.args()[1].clone());
        let cond = apply_known_equalities(c, &cond, &known)?;
        if is_false(&cond) || contradicts_known(c, &cond, &known)? {
            continue;
        }
        let mut inner = known.clone();
        if !is_true(&cond) {
            inner.push(cond.clone());
        }
        if !piecewise_residual_vanishes(c, &expr, &inner)? {
            return Ok(false);
        }
        if is_true(&cond) {
            break;
        }
        if let Some(n) = negated_relation(c, &cond)? {
            known.push(n);
        }
    }
    Ok(true)
}

/// Whether `e` is finite at every value of its symbols: sums, products and
/// positive integer powers of finite parts, and entire functions of them. A
/// symbol not known to be extended real or infinite ranges over the finite
/// complex numbers.
fn finite_everywhere(e: &Expr) -> bool {
    match e.node() {
        Node::Symbol(_) => {
            let f = crate::assume::facts(e);
            f.finite() == Some(true) || (f.finite().is_none() && f.extended_real().is_none())
        }
        Node::Add(args) | Node::Mul(args) => args.iter().all(finite_everywhere),
        Node::Pow([base, exponent]) => {
            crate::assume::facts(exponent).integer() == Some(true)
                && crate::assume::facts(exponent).positive() == Some(true)
                && finite_everywhere(base)
        }
        Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, args) => {
            args.iter().all(finite_everywhere)
        }
        _ => e.args().is_empty() && crate::assume::facts(e).finite() == Some(true),
    }
}

/// `e` with every known `Eq(symbol, value)` (either side a symbol)
/// substituted.
fn apply_known_equalities(c: &Context, e: &Expr, known: &[Expr]) -> Result<Expr> {
    let mut e = e.clone();
    for k in known {
        if !is_kind(k, Compound::Equality) {
            continue;
        }
        let (l, r) = (lhs(k), rhs(k));
        if matches!(l.node(), Node::Symbol(_)) {
            e = subs(c, &e, &l, &r)?;
        } else if matches!(r.node(), Node::Symbol(_)) {
            e = subs(c, &e, &r, &l)?;
        }
    }
    Ok(e)
}

/// Whether `cond` is `Eq(p, q)` while `Ne(p, q)` is known, or the reverse.
fn contradicts_known(c: &Context, cond: &Expr, known: &[Expr]) -> Result<bool> {
    let Some(n) = negated_relation(c, cond)? else {
        return Ok(false);
    };
    Ok(known.contains(&n))
}

/// `Ne` for `Eq` and `Eq` for `Ne`; `None` for other conditions.
fn negated_relation(c: &Context, cond: &Expr) -> Result<Option<Expr>> {
    let kind = if is_kind(cond, Compound::Equality) {
        Compound::Unequality
    } else if is_kind(cond, Compound::Unequality) {
        Compound::Equality
    } else {
        return Ok(None);
    };
    Ok(Some(c.relational(kind, &lhs(cond), &rhs(cond))?))
}

fn powi_e(c: &Context, b: &Expr, e: &Expr) -> Expr {
    pow(c, b, e)
}

/// The function of a `checkodesol` call when not given.
pub fn checkodesol_func(c: &Context, ode: &Expr, sols: &[Expr]) -> Result<Expr> {
    let l = if is_eq(ode) { lhs(ode) } else { ode.clone() };
    match preprocess(c, &l, None) {
        Ok((_, f)) => Ok(f),
        Err(Error::InvalidArgument(_)) => {
            let mut funcs: Vec<Expr> = vec![];
            for s in sols {
                for f in applied_undefs(s) {
                    if !funcs.contains(&f) {
                        funcs.push(f);
                    }
                }
            }
            if funcs.len() != 1 {
                return value_err("must pass func arg to checkodesol for this case.");
            }
            Ok(funcs.pop().unwrap())
        }
        Err(e) => Err(e),
    }
}
