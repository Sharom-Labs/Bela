//! `A_1*u_1 + ... + A_n*u_n = B` with `A` and `B` in the variables and `u`:
//! the general solution is an arbitrary relation between `n` first integrals
//! of the characteristics.

use bela_core::function::FunctionHead;
use bela_core::{Context, Error, Expr, Result};
use bela_ode::ode::util::*;

use super::characteristics::first_integrals;
use super::flow::along_flow;
use crate::algebra::{is_even, isolate, plain_integral, rank, tidy};
use crate::check::{Candidate, holds};
use crate::initial::{Data, through_curve};
use crate::problem::Problem;

/// The coefficients `A` and the right side `B`.
#[derive(Clone, Debug)]
pub struct Quasilinear {
    pub coefficients: Vec<Expr>,
    pub right: Expr,
}

impl Quasilinear {
    /// `None` when the equation is not linear in the derivatives.
    pub fn new(c: &Context, problem: &Problem) -> Result<Option<Quasilinear>> {
        if problem.order() != 1 {
            return Ok(None);
        }
        let slopes = problem.slopes();
        let names: Vec<&Expr> = slopes.iter().flatten().collect();
        let mut forms = vec![problem.form.clone()];
        let numerator = numer_denom(c, &together(c, &problem.form)?).0;
        forms.push(expand(c, &numerator)?);
        'forms: for form in forms {
            let mut coefficients = vec![];
            for s in &slopes {
                let Some(s) = s else {
                    coefficients.push(c.zero());
                    continue;
                };
                let mut k = diff(c, &form, s)?;
                if names.iter().any(|p| has(&k, p)) {
                    k = simplify(c, &k)?;
                }
                if names.iter().any(|p| has(&k, p)) {
                    continue 'forms;
                }
                coefficients.push(k);
            }
            let zeros: Vec<(Expr, Expr)> = names.iter().map(|p| ((*p).clone(), c.zero())).collect();
            let right = neg(c, &c.subs_dict(&form, &zeros)?);
            if has_infinity(&right) || coefficients.iter().all(Expr::is_zero) {
                continue;
            }
            return Ok(Some(Quasilinear {
                coefficients,
                right,
            }));
        }
        Ok(None)
    }
}

/// The general solution with the arbitrary function `solvefun`, or the one
/// through initial data.
pub fn solve_quasilinear(
    c: &Context,
    problem: &Problem,
    equation: &Quasilinear,
    solvefun: &FunctionHead,
    data: &[Data],
) -> Result<Vec<Candidate>> {
    // With positive variables roots and logarithms combine. The answer has
    // to hold for the others too; if not, repeat without.
    let mut missed = None;
    for positive in [true, false] {
        let mut new = vec![];
        for v in &problem.variables {
            let name = sstr(v);
            new.push(if positive {
                c.dummy(
                    Some(&name),
                    &[(bela_core::assume::Fact::Positive, true)],
                    None,
                )?
            } else {
                dummy(c, &name)
            });
        }
        let there: Vec<(Expr, Expr)> = problem.variables.iter().cloned().zip(new.clone()).collect();
        let back: Vec<(Expr, Expr)> = new.iter().cloned().zip(problem.variables.clone()).collect();
        let mut rates = equation
            .coefficients
            .iter()
            .map(|a| xreplace(a, &there))
            .collect::<Result<Vec<_>>>()?;
        rates.push(xreplace(&equation.right, &there)?);
        let mut all = new.clone();
        all.push(problem.value.clone());
        let Some(integrals) = first_integrals(c, &all, &rates, &problem.value)? else {
            continue;
        };
        if !data.is_empty() {
            let integrals = integrals
                .iter()
                .map(|e| xreplace(e, &back))
                .collect::<Result<Vec<_>>>()?;
            for one in data {
                let Some(s) = through_curve(c, problem, &integrals, one)? else {
                    continue;
                };
                let mut open = None;
                for other in data {
                    if !other.holds(c, problem, &s)? {
                        open = Some(other);
                        break;
                    }
                }
                let Some(other) = open else {
                    return Ok(vec![s]);
                };
                missed.get_or_insert((one, other));
            }
            continue;
        }
        'answers: for answer in general_solutions(c, &all, integrals, solvefun)? {
            let mut out = vec![];
            for candidate in answer {
                let candidate = match candidate {
                    Candidate::Explicit(e) => Candidate::Explicit(xreplace(&e, &back)?),
                    Candidate::Implicit(l, r) => {
                        Candidate::Implicit(xreplace(&l, &back)?, xreplace(&r, &back)?)
                    }
                };
                if !holds(c, problem, &candidate)? {
                    continue 'answers;
                }
                out.push(candidate);
            }
            return Ok(out);
        }
    }
    if let [one] = data
        && let Some(s) = along_flow(c, problem, equation, one)?
    {
        return Ok(vec![s]);
    }
    if let Some((one, other)) = missed {
        return Err(Error::NotImplemented(format!(
            "pdsolve: the solution with {} does not meet {}",
            one.text(c, problem)?,
            other.text(c, problem)?
        )));
    }
    Ok(vec![])
}

/// The relation between the integrals: solved for the unknown `u` where one
/// integral can be, and between one of them and the others else. Each entry
/// is a whole answer, with both signs of a root.
fn general_solutions(
    c: &Context,
    variables: &[Expr],
    integrals: Vec<Expr>,
    solvefun: &FunctionHead,
) -> Result<Vec<Vec<Candidate>>> {
    let u = &variables[variables.len() - 1];
    let mut integrals: Vec<Expr> = integrals.iter().map(|e| tidy(c, e)).collect();
    integrals.sort_by_key(|e| (!has(e, u), c.count_ops(e)));
    let with_u = integrals.iter().filter(|e| has(e, u)).count();
    let name = dummy(c, "F");
    let mut out = vec![];
    for i in 0..with_u {
        let others: Vec<Expr> = integrals
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, e)| plain_integral(c, e, variables))
            .collect::<Result<_>>()?;
        // The general solution needs all integrals, independent of each other.
        let mut all = others.clone();
        all.push(integrals[i].clone());
        if rank(c, &all, variables)? < all.len() {
            continue;
        }
        let arbitrary = apply(c, solvefun, &others)?;
        if let Some(value) = isolate(c, &integrals[i], &name, u)? {
            let value = subs(c, &value, &name, &arbitrary)?;
            let mut all = vec![value.clone()];
            if is_even(c, &integrals[i], u)? {
                all.insert(0, neg(c, &value));
            }
            out.push(if with_u == 1 {
                all.into_iter().map(Candidate::Explicit).collect()
            } else {
                all.into_iter()
                    .map(|e| Candidate::Implicit(u.clone(), e))
                    .collect()
            });
        }
    }
    // The relation itself, for each: solved for `u` it can hold for one sign
    // of a root only.
    for i in 0..with_u {
        let mut others = integrals.clone();
        let left = plain_integral(c, &others.remove(i), variables)?;
        let others = others
            .iter()
            .map(|e| plain_integral(c, e, variables))
            .collect::<Result<Vec<_>>>()?;
        out.push(vec![Candidate::Implicit(
            left,
            apply(c, solvefun, &others)?,
        )]);
    }
    Ok(out)
}
