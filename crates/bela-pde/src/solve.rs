//! `pdsolve` and `classify_pde`: SymPy's methods first, then the ones here.

use bela_core::function::FunctionHead;
use bela_core::{Context, Error, Expr, Func, Result};
use bela_ode::ode::deutils::preprocess;
use bela_ode::ode::util::*;
use bela_ode::pde::{self, PDE_ALLHINTS, PdeAllValue, PdeMatch, PdsolveOut};

use crate::check::{Candidate, Verdict, verdict};
use crate::constant::{ConstantCoefficients, solve_constant_coefficients};
use crate::first::{Quasilinear, solve_nonlinear, solve_quasilinear};
use crate::hints::{CHARACTERISTICS, COMPLETE_INTEGRAL, FACTORED, OWN, REDUCED, SEPARATED};
use crate::initial::Data;
use crate::problem::Problem;
use crate::reduction::{Reduced, solve_reduced};
use crate::separation::solve_separated;
use crate::work::{attempt, within};

/// The most work for SymPy's method; then the ones here take over.
const SYMPY_WORK: u64 = 10_000_000;
/// An answer of SymPy's method with more operations gives way to one here
/// that has a third of them at most, unless it is a `Piecewise` with special
/// cases.
const LONG: i64 = 50;

/// What one method returns.
#[derive(Clone, Debug)]
pub enum Solutions {
    One(Expr),
    Several(Vec<Expr>),
}

impl Solutions {
    pub fn list(&self) -> &[Expr] {
        match self {
            Solutions::One(e) => std::slice::from_ref(e),
            Solutions::Several(all) => all,
        }
    }
}

/// What `pdsolve` returns: solutions, or for `hint='all'` the dictionary.
#[derive(Clone, Debug)]
pub enum PdeAnswer {
    Solutions(Solutions),
    All(Vec<(String, PdeAllValue)>),
}

/// `classify_pde(eq, func, dict=True)`. The methods here have no match data.
#[derive(Clone, Debug)]
pub struct Classification {
    pub order: usize,
    pub hints: Vec<(String, Option<PdeMatch>)>,
    pub default: Option<String>,
    /// `None` for an equation without derivatives.
    pub ordered: Option<Vec<String>>,
    pub as_tuple: bool,
}

/// `classify_pde(eq, func, dict, prep)`.
pub fn classify_pde(
    c: &Context,
    eq: &Expr,
    func: Option<&Expr>,
    prep: bool,
) -> Result<Classification> {
    let function = match func {
        Some(f) => f.clone(),
        None => {
            let left = if is_eq(eq) { lhs(eq) } else { eq.clone() };
            preprocess(c, &left, None)?.1
        }
    };
    let mut out = if function.args().len() == 2 {
        let r = pde::classify_pde(c, eq, func, prep)?;
        Classification {
            order: r.order,
            hints: r.hints.into_iter().map(|(h, m)| (h, Some(m))).collect(),
            default: r.default,
            ordered: r.ordered,
            as_tuple: r.as_tuple,
        }
    } else {
        let whole = if is_eq(eq) {
            sub(c, &lhs(eq), &rhs(eq))
        } else {
            eq.clone()
        };
        let order = bela_ode::ode::ode_order(&whole, &function);
        Classification {
            order,
            hints: vec![],
            default: None,
            ordered: (order > 0).then(Vec::new),
            as_tuple: false,
        }
    };
    if out.default.is_some() || out.order == 0 {
        return Ok(out);
    }
    for hint in own_methods(c, eq, &function)? {
        out.hints.push((hint.to_string(), None));
        out.default.get_or_insert_with(|| hint.to_string());
        out.ordered
            .get_or_insert_with(Vec::new)
            .push(hint.to_string());
    }
    Ok(out)
}

/// The methods here that apply by the form of the equation.
fn own_methods(c: &Context, eq: &Expr, function: &Expr) -> Result<Vec<&'static str>> {
    let Some(problem) = Problem::new(c, eq, function)? else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    if problem.order() == 1 {
        out.push(if Quasilinear::new(c, &problem)?.is_some() {
            CHARACTERISTICS
        } else {
            COMPLETE_INTEGRAL
        });
    } else {
        if ConstantCoefficients::new(c, &problem)?.is_some() {
            out.push(FACTORED);
        }
        if Reduced::new(c, &problem)?.is_some() {
            out.push(REDUCED);
        }
    }
    Ok(out)
}

/// `pdsolve(eq, func, hint, solvefun, ics)`.
pub fn pdsolve(
    c: &Context,
    eq: &Expr,
    func: Option<&Expr>,
    hint: &str,
    solvefun: &FunctionHead,
    ics: &[(Expr, Expr)],
) -> Result<PdeAnswer> {
    let whole = if is_eq(eq) {
        sub(c, &lhs(eq), &rhs(eq))
    } else {
        eq.clone()
    };
    let (whole, function) = preprocess(c, &whole, func)?;
    let two = function.args().len() == 2;
    let data = Data::read(c, &function, ics)?;
    if !data.is_empty() && hint != "default" && !OWN.contains(&hint) {
        return not_impl(format!("initial data with the hint {hint}"));
    }
    if hint == "default" {
        return solve_default(c, &whole, &function, solvefun, &data).map(PdeAnswer::Solutions);
    }
    if OWN.contains(&hint) {
        if let Some(problem) = Problem::new(c, &whole, &function)?
            && let Some(s) = own_solution(c, &problem, hint, solvefun, &data)?
        {
            return Ok(PdeAnswer::Solutions(s));
        }
        return value_err(format!("PDE {} does not match hint {hint}", sstr(&whole)));
    }
    if two {
        let known = pde::classify_pde(c, &whole, Some(&function), false)?.default;
        if known.is_some() || !["all", "all_Integral", "best"].contains(&hint) {
            let problem = Problem::new(c, &whole, &function)?;
            return Ok(match pde::pdsolve(c, eq, func, hint, solvefun)? {
                PdsolveOut::Sol(s) => {
                    not_wrong(c, problem.as_ref(), hint, &s)?;
                    PdeAnswer::Solutions(Solutions::One(s))
                }
                PdsolveOut::All(all) => PdeAnswer::All(only_right(c, problem.as_ref(), all)?),
            });
        }
    } else if PDE_ALLHINTS.contains(&hint) {
        return value_err(format!("PDE {} does not match hint {hint}", sstr(&whole)));
    }
    if !["all", "all_Integral", "best"].contains(&hint) {
        return value_err(format!("Hint not recognized: {hint}"));
    }
    let classes = classify_pde(c, &whole, Some(&function), false)?;
    let mut out = vec![
        ("order".to_string(), PdeAllValue::Order(classes.order)),
        ("default".to_string(), PdeAllValue::Hint(classes.default)),
    ];
    for (h, _) in classes.hints {
        let value = match solve_with(c, &whole, &function, &h, solvefun, &[])? {
            Some(Solutions::One(s)) => PdeAllValue::Sol(s),
            Some(Solutions::Several(s)) => PdeAllValue::Sol(tuple(c, s)),
            None => PdeAllValue::Failed(cannot_solve(&whole)),
        };
        out.push((h, value));
    }
    Ok(PdeAnswer::All(out))
}

/// An error where the answer of SymPy's method `hint` fails in the equation,
/// or is no equation: `False`, from a division by zero.
fn not_wrong(c: &Context, problem: Option<&Problem>, hint: &str, s: &Expr) -> Result<()> {
    if let Some(p) = problem
        && (!is_eq(s)
            || lhs(s) == p.function
                && verdict(c, p, &Candidate::Explicit(rhs(s)))? == Verdict::Fails)
    {
        return not_impl(format!(
            "pdsolve: the hint {hint} gives no right solution of {}. \
             pdsolve without a hint may solve it.",
            sstr(&p.equation)
        ));
    }
    Ok(())
}

/// The entries for `hint='all'`, with the error in place of a wrong answer.
/// As for a method that fails, it comes after the answers.
fn only_right(
    c: &Context,
    problem: Option<&Problem>,
    all: Vec<(String, PdeAllValue)>,
) -> Result<Vec<(String, PdeAllValue)>> {
    let (mut out, mut failed) = (vec![], vec![]);
    for (hint, value) in all {
        let wrong = match &value {
            PdeAllValue::Sol(s) => not_wrong(c, problem, &hint, s),
            PdeAllValue::Failed(_) => {
                failed.push((hint, value));
                continue;
            }
            _ => Ok(()),
        };
        match wrong {
            Ok(()) => out.push((hint, value)),
            Err(e @ Error::NotImplemented(_)) => failed.push((hint, PdeAllValue::Failed(e))),
            Err(e) => return Err(e),
        }
    }
    out.extend(failed);
    Ok(out)
}

fn cannot_solve(eq: &Expr) -> Error {
    Error::NotImplemented(format!("psolve: Cannot solve {}", sstr(eq)))
}

/// SymPy's answer where it has a right one, or one that the check cannot
/// decide and no method here replaces.
fn solve_default(
    c: &Context,
    eq: &Expr,
    function: &Expr,
    solvefun: &FunctionHead,
    data: &[Data],
) -> Result<Solutions> {
    let problem = Problem::new(c, eq, function)?;
    let mut failure = None;
    let mut undecided = None;
    let mut shorter = None;
    if function.args().len() == 2 && data.is_empty() {
        let found = within(SYMPY_WORK, || {
            pde::pdsolve(c, eq, Some(function), "default", solvefun)
        })?
        .unwrap_or_else(|| Err(cannot_solve(eq)));
        match found {
            Ok(PdsolveOut::Sol(s)) if is_eq(&s) => {
                let right = match &problem {
                    Some(p) => verdict(c, p, &Candidate::Explicit(rhs(&s)))?,
                    None => Verdict::Holds,
                };
                match right {
                    Verdict::Holds if c.count_ops(&s) <= LONG || has_func(&s, Func::Piecewise) => {
                        return Ok(Solutions::One(s));
                    }
                    Verdict::Holds => {
                        shorter = Some(c.count_ops(&s) / 3);
                        undecided = Some(s);
                    }
                    Verdict::Unknown => undecided = Some(s),
                    Verdict::Fails => {}
                }
            }
            Ok(PdsolveOut::Sol(_)) => {}
            Ok(PdsolveOut::All(_)) => {}
            // An equation without derivatives of the function, for one.
            Err(e @ (Error::NotImplemented(_) | Error::InvalidArgument(_) | Error::Index(_))) => {
                failure = Some(e);
            }
            Err(e) => return Err(e),
        }
    }
    if let Some(p) = &problem {
        let mut hints = own_methods(c, eq, function)?;
        if data.len() > 2 {
            hints.push(SEPARATED);
        }
        for hint in hints {
            let mut found = if shorter.is_some() {
                // There is a right answer already.
                within(SYMPY_WORK, || own_solution(c, p, hint, solvefun, data))?.unwrap_or(Ok(None))
            } else {
                own_solution(c, p, hint, solvefun, data)
            };
            if undecided.is_some() {
                found = Ok(attempt(found)?);
            }
            match found {
                Ok(Some(s)) => {
                    let size: i64 = s.list().iter().map(|e| c.count_ops(e)).sum();
                    if shorter.is_none_or(|most| size <= most) {
                        return Ok(s);
                    }
                }
                Ok(None) => {}
                Err(e) => return Err(e),
            }
        }
    }
    if let Some(s) = undecided {
        return Ok(Solutions::One(s));
    }
    match failure {
        Some(e @ Error::InvalidArgument(_)) => Err(e),
        _ => Err(cannot_solve(eq)),
    }
}

fn solve_with(
    c: &Context,
    eq: &Expr,
    function: &Expr,
    hint: &str,
    solvefun: &FunctionHead,
    data: &[Data],
) -> Result<Option<Solutions>> {
    match Problem::new(c, eq, function)? {
        Some(problem) => own_solution(c, &problem, hint, solvefun, data),
        None => Ok(None),
    }
}

fn own_solution(
    c: &Context,
    problem: &Problem,
    hint: &str,
    solvefun: &FunctionHead,
    data: &[Data],
) -> Result<Option<Solutions>> {
    let found: Vec<Candidate> = match hint {
        CHARACTERISTICS => match Quasilinear::new(c, problem)? {
            Some(q) => solve_quasilinear(c, problem, &q, solvefun, data)?,
            None => vec![],
        },
        COMPLETE_INTEGRAL if !data.is_empty() => vec![],
        COMPLETE_INTEGRAL => solve_nonlinear(c, problem, solvefun)?,
        FACTORED => match ConstantCoefficients::new(c, problem)? {
            Some(q) => solve_constant_coefficients(c, problem, &q, solvefun, data)?
                .into_iter()
                .collect(),
            None => vec![],
        },
        REDUCED if data.is_empty() => match Reduced::new(c, problem)? {
            Some(r) => solve_reduced(c, problem, &r, solvefun)?
                .into_iter()
                .collect(),
            None => vec![],
        },
        SEPARATED => solve_separated(c, problem, data)?.into_iter().collect(),
        _ => vec![],
    };
    let mut all = found
        .iter()
        .map(|s| as_equation(c, problem, s))
        .collect::<Result<Vec<_>>>()?;
    Ok(match all.len() {
        0 => None,
        1 => all.pop().map(Solutions::One),
        _ => Some(Solutions::Several(all)),
    })
}

/// The solution as an equation for the function.
fn as_equation(c: &Context, problem: &Problem, solution: &Candidate) -> Result<Expr> {
    match solution {
        Candidate::Explicit(e) => eq(c, &problem.function, e),
        Candidate::Implicit(left, right) => {
            let at = |e: &Expr| xreplace(e, &[(problem.value.clone(), problem.function.clone())]);
            eq(c, &at(left)?, &at(right)?)
        }
    }
}
