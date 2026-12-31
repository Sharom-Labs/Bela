//! Linear equations where every derivative is by one variable `v` at least:
//! an equation of a lower order for `w = diff(u, v)`, then an integration.

use bela_core::function::FunctionHead;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;

use crate::algebra::{antiderivative, tidy};
use crate::check::{Candidate, holds};
use crate::constant::arbitrary_functions;
use crate::first::{Quasilinear, solve_quasilinear};
use crate::problem::Problem;

/// The equation for `w = diff(u, by)`.
#[derive(Clone, Debug)]
pub struct Reduced {
    by: Expr,
    equation: Problem,
}

impl Reduced {
    /// `None` unless the equation is linear, of the second order, and has
    /// such a variable.
    pub fn new(c: &Context, problem: &Problem) -> Result<Option<Reduced>> {
        if problem.order() != 2 || has(&problem.form, &problem.value) {
            return Ok(None);
        }
        for (_, name) in &problem.derivatives {
            let k = diff(c, &problem.form, name)?;
            if problem.derivatives.iter().any(|(_, p)| has(&k, p)) {
                return Ok(None);
            }
        }
        let shared = |v: &&Expr| problem.derivatives.iter().all(|(by, _)| by.contains(v));
        let Some(by) = problem.variables.iter().find(shared).cloned() else {
            return Ok(None);
        };
        let w = apply(c, &FunctionHead::undefined("_w", &[])?, &problem.variables)?;
        let mut names = vec![];
        for (variables, name) in &problem.derivatives {
            let mut rest = variables.clone();
            if let Some(i) = rest.iter().position(|v| *v == by) {
                rest.remove(i);
            }
            let value = match rest.as_slice() {
                [] => w.clone(),
                [v] => diff(c, &w, v)?,
                _ => return Ok(None),
            };
            names.push((name.clone(), value));
        }
        let equation = xreplace(&problem.form, &names)?;
        Ok(Problem::new(c, &equation, &w)?.map(|equation| Reduced { by, equation }))
    }
}

/// The general solution, with an arbitrary function for the integration.
pub fn solve_reduced(
    c: &Context,
    problem: &Problem,
    reduced: &Reduced,
    solvefun: &FunctionHead,
) -> Result<Option<Candidate>> {
    let Some(q) = Quasilinear::new(c, &reduced.equation)? else {
        return Ok(None);
    };
    let functions = arbitrary_functions(problem, solvefun, 2)?;
    let [first, second] = functions.as_slice() else {
        return Ok(None);
    };
    let found = solve_quasilinear(c, &reduced.equation, &q, first, &[])?;
    let [Candidate::Explicit(slope)] = found.as_slice() else {
        return Ok(None);
    };
    let others: Vec<Expr> = problem
        .variables
        .iter()
        .filter(|v| **v != reduced.by)
        .cloned()
        .collect();
    let mut terms = vec![apply(c, second, &others)?];
    let slopes = c.make_add_args(&expand(c, slope)?);
    let single = slopes.iter().filter(|e| calls(e, first) > 0).count() == 1;
    for term in slopes {
        let whole = integrated(c, &term, first, &reduced.by, single)?;
        let constant = single && calls(&term, first) > 0;
        terms.push(if constant {
            as_independent(c, &whole, &problem.variables, Some(false)).1
        } else {
            whole
        });
    }
    let candidate = Candidate::Explicit(add(c, terms));
    Ok(holds(c, problem, &candidate)?.then_some(candidate))
}

fn calls(e: &Expr, arbitrary: &FunctionHead) -> usize {
    arbitrary_calls(e, arbitrary).len()
}

fn arbitrary_calls(e: &Expr, arbitrary: &FunctionHead) -> Vec<Expr> {
    atoms_where(e, |e| {
        is_applied_undef(e) && head(e).map(|h| h.id()) == Some(arbitrary.id())
    })
}

/// The integral of a term by `v`. With `single`, the arbitrary function is
/// in this term only and stands for its own antiderivative where the rest
/// does not depend on `v`.
fn integrated(
    c: &Context,
    term: &Expr,
    arbitrary: &FunctionHead,
    v: &Expr,
    single: bool,
) -> Result<Expr> {
    let inner = arbitrary_calls(term, arbitrary);
    let [f] = inner.as_slice() else {
        return antiderivative(c, term, v, &[]);
    };
    let (k, moving) = as_independent(c, term, std::slice::from_ref(f), Some(false));
    if moving != *f || !has(f, v) {
        let (rest, by_v) = as_independent(c, term, std::slice::from_ref(v), Some(false));
        return Ok(m2(c, &rest, &antiderivative(c, &by_v, v, &[])?));
    }
    let inside: Vec<Expr> = f.args().iter().filter(|e| has(e, v)).cloned().collect();
    if let [e] = inside.as_slice() {
        let rate = tidy(c, &diff(c, e, v)?);
        if single && !has(&k, v) && !has(&rate, v) {
            return Ok(tidy(c, &m2(c, &div(c, &k, &rate), f)));
        }
    }
    antiderivative(c, term, v, &[])
}
