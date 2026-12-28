//! Imposing one equation on one partial solution of a system.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::candidates::{Candidates, candidates};
use super::periods::{Period, Replacement, Zeros, is_opaque, zeros};
use super::substitution::{Sol, listed, values};
use crate::Context;
use crate::build::logic::is_expr;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::set_node::{is_false, is_finiteset, is_imageset, is_true, set_kind};
use crate::util::has;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Solver {
    Real,
    Complex,
}

/// A partial solution and everything still required of it.
#[derive(Clone, Default)]
pub(crate) struct Branch {
    /// The solved unknowns. Values mention `periods` by name.
    pub sol: Sol,
    pub periods: Vec<Period>,
    pub excluded: Sol,
    pub within: Sol,
    /// Conditions in the unknowns of the system that `sol` may violate.
    pub conditions: Vec<Expr>,
    /// Equations that could not be solved, with the number of solved
    /// unknowns at the last attempt.
    pub unsolved: Vec<(usize, usize)>,
}

/// What one equation says about a partial solution.
pub(crate) enum Imposed {
    NoSolution,
    /// No unknown could be isolated: the equation is still a condition.
    Unsolved,
    /// Every solution of the equation is in one of these branches, unless
    /// `partial`: then the equation is also still a condition on the
    /// original branch.
    Branches {
        branches: Vec<Branch>,
        partial: bool,
    },
}

pub(crate) struct System<'a> {
    pub equations: Vec<Expr>,
    pub known: &'a [Expr],
    pub unknowns: Vec<Expr>,
}

impl System<'_> {
    /// The unknowns `e` still depends on.
    pub fn unsolved_in(&self, c: &Context, e: &Expr) -> Vec<Expr> {
        let free = c.free_symbols(e);
        let mut out: Vec<Expr> = self
            .unknowns
            .iter()
            .filter(|s| free.contains(*s) && !self.known.contains(s))
            .cloned()
            .collect();
        out.sort_by_cached_key(crate::order::sort_key);
        out
    }
}

pub(crate) fn get<'a>(s: &'a Sol, k: &Expr) -> Option<&'a Expr> {
    s.iter().find(|(a, _)| a == k).map(|(_, v)| v)
}

fn set_value(s: &mut Sol, k: &Expr, v: Expr) {
    match s.iter_mut().find(|(a, _)| a == k) {
        Some(e) => e.1 = v,
        None => s.push((k.clone(), v)),
    }
}

impl Branch {
    /// `e` with the solved unknowns replaced, or `None` when one of them
    /// has a set for a value.
    pub fn apply(&self, c: &Context, e: &Expr) -> Result<Option<Expr>> {
        if self.sol.iter().any(|(s, v)| is_opaque(v) && has(e, s)) {
            return Ok(None);
        }
        c.subs_dict(e, &self.sol).map(Some)
    }

    /// This branch with periods replaced as `only` says.
    fn specialized(&self, c: &Context, only: Vec<(Expr, Replacement)>) -> Result<Vec<Branch>> {
        let mut out = vec![];
        for (n, replacement) in only {
            let mut branch = self.clone();
            for (_, v) in &mut branch.sol {
                if has(v, &n) {
                    *v = c.expand_(&c.subs(v, &n, &replacement.value)?);
                }
            }
            branch.periods.retain(|(p, _)| *p != n);
            branch.periods.extend(replacement.period);
            out.push(branch);
        }
        Ok(out)
    }

    /// Require `e = 0`, an expression without unsolved unknowns.
    fn require_zero(&self, c: &Context, e: &Expr) -> Result<Imposed> {
        Ok(match zeros(c, e, &self.periods)? {
            Zeros::Always => Imposed::Branches {
                branches: vec![self.clone()],
                partial: false,
            },
            Zeros::Never => Imposed::NoSolution,
            Zeros::Unknown => Imposed::Unsolved,
            Zeros::Only(only) => Imposed::Branches {
                branches: self.specialized(c, only)?,
                partial: false,
            },
        })
    }

    /// Require a condition in the unknowns of the system.
    pub fn require(&self, c: &Context, condition: &Expr) -> Result<Imposed> {
        let holds = || Imposed::Branches {
            branches: vec![self.clone()],
            partial: false,
        };
        let applied = match self.apply(c, condition) {
            Ok(Some(e)) => e,
            Ok(None) | Err(Error::Type(_) | Error::RelationalTruth(_)) => {
                return Ok(Imposed::Unsolved);
            }
            Err(e) => return Err(e),
        };
        if is_true(&applied) {
            return Ok(holds());
        }
        if is_false(&applied) {
            return Ok(Imposed::NoSolution);
        }
        match applied.node() {
            Node::Compound(Compound::Equality, sides) if sides.iter().all(is_expr) => {
                self.require_zero(c, &c.sub(&sides[0], &sides[1])?)
            }
            _ => Ok(Imposed::Unsolved),
        }
    }
}

/// `solveset(equation, symbol)` as candidates, or `None` when `solveset`
/// rejects the equation.
fn solve_for(
    c: &Context,
    equation: &Expr,
    symbol: &Expr,
    solver: Solver,
    union_complex: bool,
) -> Result<Option<Candidates>> {
    let attempt = || -> Result<Expr> {
        let domain = match solver {
            Solver::Real => c.reals(),
            Solver::Complex => c.complexes(),
        };
        let solutions = c.solveset(equation, symbol, &domain)?;
        if union_complex && solver == Solver::Real {
            let kind = set_kind(&solutions);
            if !is_imageset(&solutions) && kind != Some(Compound::ConditionSet) {
                let complex = c.solveset(equation, symbol, &c.complexes())?;
                if is_finiteset(&solutions) && is_finiteset(&complex) {
                    // Some may only look different in the real domain.
                    let points: Vec<Vec<Expr>> = c
                        .elements(&complex)
                        .iter()
                        .filter_map(|v| values(c, std::slice::from_ref(v)))
                        .collect();
                    let others: Vec<Expr> = c
                        .elements(&solutions)
                        .iter()
                        .filter(|v| !listed(c, std::slice::from_ref(*v), &points))
                        .cloned()
                        .collect();
                    return c.union2(&c.finite_set(others, true)?, &complex);
                }
                return c.union2(&solutions, &complex);
            }
        }
        Ok(solutions)
    };
    let solutions = match attempt() {
        Ok(s) => s,
        Err(Error::InvalidArgument(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    if !is_finiteset(&solutions)
        && !matches!(
            set_kind(&solutions),
            Some(
                Compound::ImageSet
                    | Compound::Complement
                    | Compound::Intersection
                    | Compound::ConditionSet
                    | Compound::Union
                    | Compound::EmptySet
            )
        )
    {
        return Err(Error::NotImplemented(format!(
            "nonlinsolve cannot handle solution of type {} for symbol {}. Got {} from equation {}.",
            crate::order::class_name(&solutions),
            symbol,
            solutions,
            equation
        )));
    }
    candidates(c, &solutions, symbol).map(Some)
}

/// A rational affine equation determines its first unknown everywhere over
/// the complex plane. Every other isolation expresses its value in terms of
/// that first unknown, so the general branch loop would discard it anyway.
/// Keep nontrivial domains, coefficients and real-only solving on the full
/// `solveset` path.
fn affine_candidate(
    c: &Context,
    equation: &Expr,
    unknowns: &[Expr],
) -> Result<Option<(Expr, Candidates)>> {
    if !unknowns.iter().all(|x| {
        matches!(x.node(), Node::Symbol(s)
            if s.given().is_empty() && s.custom_assumptions().is_empty()
            && s.declared_domain().is_none() && s.subclass().is_none()
            && s.dummy_index().is_none() && !s.is_wild() && !s.is_wild_function())
    }) {
        return Ok(None);
    }
    let Some((constant, coefficients)) = c.lin_eq2dict(equation, unknowns) else {
        return Ok(None);
    };
    let exact = |e: &Expr| e.as_number().is_some_and(|n| n.is_exact());
    if !exact(&constant)
        || coefficients.len() != unknowns.len()
        || !coefficients.iter().all(|(_, a)| exact(a) && !a.is_zero())
    {
        return Ok(None);
    }
    let Some(pivot) = unknowns.first() else {
        return Ok(None);
    };
    let Some((_, slope)) = coefficients.iter().find(|(x, _)| x == pivot) else {
        return Ok(None);
    };
    let rest = c.add_(
        std::iter::once(constant)
            .chain(
                coefficients
                    .iter()
                    .filter(|(x, _)| x != pivot)
                    .map(|(x, a)| c.mul_(vec![a.clone(), x.clone()])),
            )
            .collect(),
    );
    let value = c.div(&c.sub(&c.zero(), &rest)?, slope)?;
    Ok(Some((pivot.clone(), Candidates::single(value))))
}

/// Impose equation `index` of the system on `branch`. `later` is set when
/// another equation came first.
pub(crate) fn impose(
    c: &Context,
    system: &System<'_>,
    index: usize,
    branch: &Branch,
    solver: Solver,
    later: bool,
) -> Result<Imposed> {
    let Some(equation) = branch.apply(c, &system.equations[index])? else {
        return Ok(Imposed::Unsolved);
    };
    if is_true(&equation) {
        return Ok(Imposed::Branches {
            branches: vec![branch.clone()],
            partial: false,
        });
    }
    if is_false(&equation) {
        return Ok(Imposed::NoSolution);
    }
    let equation = c.expand_(&equation);
    let unsolved = system.unsolved_in(c, &equation);
    if unsolved.is_empty() {
        return branch.require_zero(c, &equation);
    }
    // An `Abs` of known values is a constant.
    let abs = |e: &Expr| {
        crate::util::has_where(e, |n| {
            crate::util::is_func(n, crate::Func::Abs) && unsolved.iter().any(|x| has(n, x))
        })
    };
    if solver == Solver::Complex && abs(&equation) {
        if !abs(&system.equations[index]) {
            // It came with a value found for another unknown.
            return Ok(Imposed::Unsolved);
        }
        return Err(Error::NotImplemented(
            "nonlinsolve cannot solve equations with Abs in the complex domain".into(),
        ));
    }
    let mut per_symbol = vec![];
    let mut complete = true;
    // On later equations the real pass already unions in the complex roots.
    // The first equation of that pass must still respect the real domain.
    if (solver == Solver::Complex || later)
        && let Some(candidate) = affine_candidate(c, &equation, &unsolved)?
    {
        per_symbol.push(candidate);
    } else {
        for symbol in unsolved {
            match solve_for(c, &equation, &symbol, solver, later)? {
                Some(found) => {
                    complete &= found.complete;
                    per_symbol.push((symbol, found));
                }
                None => complete = false,
            }
        }
    }
    // Solved completely for one unknown, the equation needs no more.
    let solved = per_symbol
        .iter()
        .any(|(_, found)| found.complete && !found.values.is_empty());
    // `y = asin(x)` holds without a condition, `x = sin(y)` needs one.
    per_symbol.sort_by_key(|(_, found)| found.has_conditions());
    let own = c.relational(Compound::Equality, &system.equations[index], &c.zero())?;
    let mut branches: Vec<Branch> = vec![];
    let mut isolated: Vec<Expr> = vec![];
    // Values no solution has for an unknown, such as 0 for `x` in `y/x = 1`,
    // also when the equation is solved for another unknown.
    let mut never: Sol = vec![];
    for (symbol, found) in per_symbol {
        if solved && !found.complete {
            continue;
        }
        if let (true, Some((first, rest))) = (found.complete, found.values.split_first()) {
            let common = first.excluded.iter().filter(|set| {
                rest.iter().all(|v| v.excluded.contains(set))
                    && !found
                        .values
                        .iter()
                        .flat_map(|v| &v.periods)
                        .any(|(n, _)| has(set, n))
            });
            never.extend(common.map(|set| (symbol.clone(), set.clone())));
        }
        let any = !found.values.is_empty();
        for candidate in found.values {
            let free = c.free_symbols(&candidate.value);
            if isolated.iter().any(|s| free.contains(s)) {
                continue;
            }
            let mut next = branch.clone();
            if !is_opaque(&candidate.value) {
                for (_, v) in &mut next.sol {
                    if !is_opaque(v) {
                        *v = c.subs(v, &symbol, &candidate.value)?;
                    }
                }
            }
            set_value(&mut next.sol, &symbol, candidate.value);
            next.periods.extend(candidate.periods);
            let local = |e: &Expr, periods: &[Period]| periods.iter().any(|(n, _)| has(e, n));
            for condition in candidate.conditions {
                // Periods are not unknowns: state the equation instead.
                next.conditions.push(if local(&condition, &next.periods) {
                    own.clone()
                } else {
                    condition
                });
            }
            for (sets, bounds) in [
                (candidate.excluded, &mut next.excluded),
                (candidate.within, &mut next.within),
            ] {
                for set in sets {
                    if local(&set, &next.periods) {
                        next.conditions.push(own.clone());
                    } else {
                        bounds.push((symbol.clone(), set));
                    }
                }
            }
            branches.push(next);
        }
        if any {
            isolated.push(symbol);
        }
    }
    for branch in &mut branches {
        for (symbol, set) in &never {
            let known = branch.excluded.iter().any(|(s, e)| s == symbol && e == set);
            if !known {
                branch.excluded.push((symbol.clone(), set.clone()));
            }
        }
    }
    let partial = !complete && !solved;
    Ok(match (branches.is_empty(), partial) {
        (true, true) => Imposed::Unsolved,
        (true, false) => Imposed::NoSolution,
        (false, _) => Imposed::Branches { branches, partial },
    })
}
