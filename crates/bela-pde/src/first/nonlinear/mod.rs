//! Nonlinear equations of the first order: complete integrals, with as many
//! constants as there are variables.

mod charpit;
mod forms;

use bela_core::function::FunctionHead;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;
use bela_polytools::prelude::*;

use super::quasilinear::{Quasilinear, solve_quasilinear};
use crate::algebra::tidy;
use crate::check::{Candidate, holds};
use crate::problem::Problem;

type Method = fn(&Context, &Equation) -> Result<Vec<Candidate>>;

/// `form(x, u, p) = 0`, with a symbol for every slope.
#[derive(Clone, Debug)]
struct Equation {
    form: Expr,
    variables: Vec<Expr>,
    value: Expr,
    slopes: Vec<Expr>,
    /// `C1`, `C2`, ..., one for each variable.
    constants: Vec<Expr>,
}

impl Equation {
    fn new(c: &Context, problem: &Problem) -> Equation {
        let taken = c.free_symbols(&problem.equation);
        let constants = (1..)
            .map(|i| symbol(c, &format!("C{i}")))
            .filter(|s| !taken.contains(s))
            .take(problem.variables.len())
            .collect();
        Equation {
            form: problem.form.clone(),
            variables: problem.variables.clone(),
            value: problem.value.clone(),
            slopes: problem
                .slopes()
                .into_iter()
                .map(|s| s.unwrap_or_else(|| dummy(c, "p")))
                .collect(),
            constants,
        }
    }

    /// The equation with positive symbols for the variables and constants,
    /// and the way back.
    fn renamed(&self, c: &Context, positive: bool) -> Result<(Equation, Vec<(Expr, Expr)>)> {
        if !positive {
            return Ok((self.clone(), vec![]));
        }
        let fact = [(bela_core::assume::Fact::Positive, true)];
        let new = |all: &[Expr]| -> Result<Vec<Expr>> {
            all.iter()
                .map(|v| c.dummy(Some(&sstr(v)), &fact, None))
                .collect()
        };
        let (variables, constants) = (new(&self.variables)?, new(&self.constants)?);
        let names: Vec<(Expr, Expr)> = self
            .variables
            .iter()
            .cloned()
            .zip(variables.clone())
            .collect();
        let back = variables
            .iter()
            .cloned()
            .zip(self.variables.clone())
            .chain(constants.iter().cloned().zip(self.constants.clone()))
            .collect();
        let equation = Equation {
            form: xreplace(&self.form, &names)?,
            variables,
            constants,
            ..self.clone()
        };
        Ok((equation, back))
    }
}

/// Complete integrals, one for each branch; general solutions where the
/// equation is a product of quasilinear ones.
pub fn solve_nonlinear(
    c: &Context,
    problem: &Problem,
    solvefun: &FunctionHead,
) -> Result<Vec<Candidate>> {
    if problem.order() != 1 {
        return Ok(vec![]);
    }
    let split = product(c, problem, solvefun)?;
    if !split.is_empty() {
        return Ok(split);
    }
    // Roots combine for positive symbols; the answer has to hold for others.
    let equation = Equation::new(c, problem);
    for positive in [true, false] {
        let (equation, back) = equation.renamed(c, positive)?;
        let methods: [Method; 7] = [
            forms::slopes_only,
            forms::clairaut,
            forms::separated,
            forms::separated_below,
            forms::in_a_power,
            forms::no_variables,
            charpit::charpit,
        ];
        for method in methods {
            let found = method(c, &equation)?
                .into_iter()
                .map(|s| {
                    Ok(match s {
                        Candidate::Explicit(e) => Candidate::Explicit(xreplace(&e, &back)?),
                        Candidate::Implicit(l, r) => {
                            Candidate::Implicit(xreplace(&l, &back)?, xreplace(&r, &back)?)
                        }
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            let right = checked(c, problem, found)?;
            if !right.is_empty() {
                return Ok(right);
            }
        }
    }
    Ok(vec![])
}

/// The candidates that hold, without repetitions.
fn checked(c: &Context, problem: &Problem, all: Vec<Candidate>) -> Result<Vec<Candidate>> {
    let mut out: Vec<Candidate> = vec![];
    let mut forms: Vec<Expr> = vec![];
    for candidate in all {
        let candidate = match candidate {
            Candidate::Explicit(e) => Candidate::Explicit(tidy(c, &e)),
            relation => relation,
        };
        let form = match &candidate {
            Candidate::Explicit(e) => expand(c, e)?,
            Candidate::Implicit(l, r) => expand(c, &sub(c, l, r))?,
        };
        if !forms.contains(&form) && holds(c, problem, &candidate)? {
            forms.push(form);
            out.push(candidate);
        }
    }
    // `u = C2` next to a complete integral is a part of the answer only.
    let constants = |s: &Candidate| {
        let symbols = match s {
            Candidate::Explicit(e) => c.free_symbols(e),
            Candidate::Implicit(l, r) => c.free_symbols(&sub(c, l, r)),
        };
        let known = c.free_symbols(&problem.equation);
        symbols
            .iter()
            .filter(|s| !known.contains(*s) && !problem.variables.contains(s))
            .count()
    };
    let most = out.iter().map(constants).max().unwrap_or(0);
    out.retain(|s| constants(s) == most);
    Ok(out)
}

/// The general solutions of the factors, when all are quasilinear.
fn product(c: &Context, problem: &Problem, solvefun: &FunctionHead) -> Result<Vec<Candidate>> {
    let names: Vec<Expr> = problem.derivatives.iter().map(|(_, p)| p.clone()).collect();
    let numerator = numer_denom(c, &together(c, &problem.form)?).0;
    let Ok((_, factors)) = c.factor_list(&numerator, &names) else {
        return Ok(vec![]);
    };
    if factors.len() < 2 {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for (factor, _) in factors {
        if !names.iter().any(|p| has(&factor, p)) {
            continue;
        }
        let one = Problem {
            form: factor,
            ..problem.clone()
        };
        let Some(q) = Quasilinear::new(c, &one)? else {
            return Ok(vec![]);
        };
        let found = solve_quasilinear(c, &one, &q, solvefun, &[])?;
        if found.is_empty() {
            return Ok(vec![]);
        }
        for s in found {
            if !holds(c, problem, &s)? {
                return Ok(vec![]);
            }
            out.push(s);
        }
    }
    Ok(out)
}
