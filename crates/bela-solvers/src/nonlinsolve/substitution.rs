//! `substitution(system, symbols, result, known_symbols, exclude,
//! all_symbols)`: a system solved one equation at a time with `solveset`,
//! substituting the solutions found so far.
//!
//! An equation imposed on a partial solution has one of three outcomes
//! (`Imposed`): it gives branches (the same one, when it already holds), it
//! has no solution, or it can't be solved. An unsolved equation stays with
//! its branch. It is tried again when more unknowns have values, and what is
//! left at the end becomes a condition of the answer.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::exclusions::Restrictions;
use super::impose::{Branch, Imposed, Solver, System, get, impose};
use super::periods::{close_image, is_opaque};
use crate::Context;
use crate::build::logic::is_expr;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::set_node::set_kind;
use crate::set_node::{is_false, is_finiteset};
use crate::util::has;

/// A partial solution `{symbol: value}` (a value may be a set).
pub type Sol = Vec<(Expr, Expr)>;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NonlinsolveSubstitutionContext {
    /// `substitution(system, symbols, result, known_symbols, exclude,
    /// all_symbols)`.
    fn substitution(
        &self,
        system: &[Expr],
        symbols: &[Expr],
        result: Vec<Sol>,
        known_symbols: &[Expr],
        exclude: &[Expr],
        all_symbols: Option<&[Expr]>,
    ) -> Result<Expr>;
}

impl NonlinsolveSubstitutionContext for Context {
    fn substitution(
        &self,
        system: &[Expr],
        symbols: &[Expr],
        result: Vec<Sol>,
        known_symbols: &[Expr],
        exclude: &[Expr],
        all_symbols: Option<&[Expr]>,
    ) -> Result<Expr> {
        if system.is_empty() {
            return Ok(self.empty_set());
        }
        if symbols.is_empty() {
            return Err(Error::InvalidArgument(
                "Symbols must be given, for which solution of the system is to be found.".into(),
            ));
        }
        if !matches!(symbols[0].node(), Node::Symbol(_)) {
            return Err(Error::InvalidArgument(format!(
                "Iterable of symbols must be given as second argument, not type {}: {}",
                crate::order::class_name(&symbols[0]),
                crate::display::to_str(&symbols[0])
            )));
        }
        solve_system(
            self,
            system,
            all_symbols.unwrap_or(symbols),
            result,
            known_symbols,
            exclude,
            &[],
        )
    }
}

/// The equations, those with the fewest unknowns first.
fn ordered_equations(
    c: &Context,
    system: &[Expr],
    known: &[Expr],
    unknowns: &[Expr],
) -> Result<Vec<Expr>> {
    let equations: Vec<Expr> = system
        .iter()
        .map(|e| match e.node() {
            Node::Compound(Compound::Equality, a) => c.sub(&a[0], &a[1]),
            _ => Ok(e.clone()),
        })
        .collect::<Result<_>>()?;
    let count = System {
        equations: vec![],
        known,
        unknowns: unknowns.to_vec(),
    };
    let mut keyed: Vec<_> = equations
        .into_iter()
        .map(|e| {
            (
                count.unsolved_in(c, &e).len(),
                crate::order::node_count(&e),
                crate::order::sort_key(&e),
                e,
            )
        })
        .collect();
    keyed.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.2.cmp(&b.2))
    });
    Ok(keyed.into_iter().map(|(.., e)| e).collect())
}

/// The solutions of `system` that extend one of the partial solutions
/// `start` and satisfy the conditions `checks`.
pub(crate) fn solve_system(
    c: &Context,
    system: &[Expr],
    unknowns: &[Expr],
    start: Vec<Sol>,
    known: &[Expr],
    exclude: &[Expr],
    checks: &[Expr],
) -> Result<Expr> {
    let system = System {
        equations: ordered_equations(c, system, known, unknowns)?,
        known,
        unknowns: unknowns.to_vec(),
    };
    let mut branches = vec![];
    for sol in start {
        let mut branch = Branch {
            conditions: checks.to_vec(),
            ..Branch::default()
        };
        for (symbol, value) in sol {
            if symbol == value {
                continue;
            }
            match super::periods::open_image(c, &value)? {
                Some((value, periods)) => {
                    branch.sol.push((symbol, value));
                    branch.periods.extend(periods);
                }
                None => branch.sol.push((symbol, value)),
            }
        }
        branches.push(branch);
    }
    let mut real = solve_branches(c, &system, branches.clone(), Solver::Real)?;
    // Every solution is also a complex one: what the real pass left open is
    // decided, or stated once, by the complex pass.
    real.retain(|b| b.conditions.is_empty());
    let complex = solve_branches(c, &system, branches, Solver::Complex)?;
    if real.is_empty()
        && let [only] = &complex[..]
        && only.sol.is_empty()
        && checks.is_empty()
        && !only.conditions.is_empty()
        && only.conditions.len() == system.equations.len()
    {
        return unsolved_system(c, &system, exclude);
    }
    // A real point may only look different in the complex pass.
    let point = |b: &Branch| -> Option<Vec<Expr>> {
        if !(b.conditions.is_empty()
            && b.periods.is_empty()
            && b.excluded.is_empty()
            && b.within.is_empty())
        {
            return None;
        }
        let value = |s: &Expr| get(&b.sol, s).cloned();
        system.unknowns.iter().map(value).collect()
    };
    let points: Vec<Vec<Expr>> = complex
        .iter()
        .filter_map(|b| values(c, &point(b)?))
        .collect();
    real.retain(|b| point(b).is_none_or(|p| !listed(c, &p, &points)));
    let mut found: Vec<Found> = vec![];
    for branch in real.into_iter().chain(complex) {
        let branch = Found::new(c, &system, branch)?;
        let mut repeated = None;
        for (i, other) in found.iter().enumerate() {
            if other.same(c, &branch)? {
                repeated = Some(i);
            }
        }
        match repeated {
            // Each pass may know values the other does not exclude.
            Some(i) => {
                for bound in branch.branch.excluded {
                    if !found[i].branch.excluded.contains(&bound) {
                        found[i].branch.excluded.push(bound);
                    }
                }
            }
            None => found.push(branch),
        }
    }
    // A single point of a family of solutions is not listed beside it.
    let mut keep = vec![];
    for (i, point) in found.iter().enumerate() {
        let mut covered = false;
        for (j, family) in found.iter().enumerate() {
            covered |= i != j && family.covers(c, point)?;
        }
        keep.push(!covered);
    }
    let mut keep = keep.into_iter();
    found.retain(|_| keep.next() == Some(true));
    collect(c, &system, found, exclude)
}

/// Impose every equation of the system on every branch.
fn solve_branches(
    c: &Context,
    system: &System<'_>,
    mut branches: Vec<Branch>,
    solver: Solver,
) -> Result<Vec<Branch>> {
    for index in 0..system.equations.len() {
        let mut next = vec![];
        for branch in branches {
            extend(c, system, index, branch, solver, index > 0, &mut next)?;
        }
        branches = next;
    }
    // An equation that had too many unknowns may be solvable now.
    let mut done = vec![];
    while let Some(mut branch) = branches.pop() {
        let solved = branch.sol.len();
        if let Some(i) = branch.unsolved.iter().position(|(_, at)| *at < solved) {
            let (index, _) = branch.unsolved.remove(i);
            extend(c, system, index, branch, solver, true, &mut branches)?;
        } else {
            done.push(branch);
        }
    }
    done.reverse();
    let mut out = vec![];
    for mut branch in done {
        for (index, _) in std::mem::take(&mut branch.unsolved) {
            let own = c.relational(Compound::Equality, &system.equations[index], &c.zero())?;
            if !branch.conditions.contains(&own) {
                branch.conditions.push(own);
            }
        }
        settle(c, branch, &mut out)?;
    }
    Ok(out)
}

/// Add what equation `index` makes of `branch` to `out`.
fn extend(
    c: &Context,
    system: &System<'_>,
    index: usize,
    branch: Branch,
    solver: Solver,
    later: bool,
    out: &mut Vec<Branch>,
) -> Result<()> {
    let unsolved = |mut branch: Branch| {
        branch.unsolved.push((index, branch.sol.len()));
        branch
    };
    match impose(c, system, index, &branch, solver, later)? {
        Imposed::NoSolution => {}
        Imposed::Unsolved => out.push(unsolved(branch)),
        Imposed::Branches { branches, partial } => {
            out.extend(branches);
            if partial {
                out.push(unsolved(branch));
            }
        }
    }
    Ok(())
}

/// Decide the conditions of a branch that its values decide.
fn settle(c: &Context, mut branch: Branch, out: &mut Vec<Branch>) -> Result<()> {
    let mut open: Vec<Expr> = vec![];
    while let Some(condition) = branch.conditions.pop() {
        match branch.require(c, &condition)? {
            Imposed::NoSolution => return Ok(()),
            Imposed::Unsolved => {
                if !open.contains(&condition) {
                    open.push(condition);
                }
            }
            Imposed::Branches { mut branches, .. } => {
                if branches.len() != 1 {
                    for mut part in branches {
                        part.conditions.extend(open.iter().cloned());
                        settle(c, part, out)?;
                    }
                    return Ok(());
                }
                branch = branches.remove(0);
            }
        }
    }
    open.reverse();
    branch.conditions = open;
    out.push(branch);
    Ok(())
}

/// The whole system as a condition.
fn unsolved_system(c: &Context, system: &System<'_>, exclude: &[Expr]) -> Result<Expr> {
    let mut conditions = vec![];
    for e in &system.equations {
        conditions.push(c.relational(Compound::Equality, e, &c.zero())?);
    }
    for d in exclude {
        conditions.push(c.relational(Compound::Unequality, d, &c.zero())?);
    }
    let condition = c.and_or(true, conditions)?;
    let base = c.product_set(vec![c.complexes(); system.unknowns.len()])?;
    c.condition_set(&c.tuple_(system.unknowns.clone()), &condition, &base)
}

/// The coordinates of `point` to 40 digits, `None` if one isn't a number.
pub(super) fn values(c: &Context, point: &[Expr]) -> Option<Vec<Expr>> {
    point
        .iter()
        .map(|v| {
            if !c.free_symbols(v).is_empty() {
                return None;
            }
            c.evalf(v, 40, &Default::default()).ok()
        })
        .collect()
}

/// Whether `point` is one of the points with these [`values`], up to the
/// error of the evaluation. `false` if that isn't known.
pub(super) fn listed(c: &Context, point: &[Expr], points: &[Vec<Expr>]) -> bool {
    let size = |e: &Expr| crate::numeric::complex_value_evalf(c, e).map(|z| z.norm());
    let near = |a: &Expr, b: &Expr| {
        size(&c.sub_(a, b))
            .zip(size(b))
            .is_some_and(|(d, b)| d <= 1e-30 * (1.0 + b))
    };
    values(c, point).is_some_and(|at| {
        points
            .iter()
            .any(|p| p.iter().zip(&at).all(|(a, b)| near(a, b)))
    })
}

fn equal_values(c: &Context, a: &Expr, b: &Expr) -> bool {
    a == b || crate::assume::facts(&c.expand_(&c.sub_(a, b))).zero() == Some(true)
}

/// A finished branch: a value for every unknown (itself when it is free).
struct Found {
    sol: Sol,
    branch: Branch,
}

impl Found {
    fn new(c: &Context, system: &System<'_>, branch: Branch) -> Result<Found> {
        let mut sol = vec![];
        for s in &system.unknowns {
            let value = match get(&branch.sol, s) {
                Some(v) => close_image(c, v, &branch.periods)?,
                None => s.clone(),
            };
            sol.push((s.clone(), value));
        }
        Ok(Found { sol, branch })
    }

    fn same(&self, c: &Context, other: &Found) -> Result<bool> {
        if self.branch.conditions != other.branch.conditions {
            return Ok(false);
        }
        for ((_, a), (_, b)) in self.sol.iter().zip(&other.sol) {
            let equal = a == b
                || (!is_opaque(a) && !is_opaque(b) && equal_values(c, a, b))
                || c.dummy_eq(a, b)?;
            if !equal {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether `point` is this family at some value of its free unknowns.
    fn covers(&self, c: &Context, point: &Found) -> Result<bool> {
        let free: Sol = self
            .sol
            .iter()
            .zip(&point.sol)
            .filter(|((s, v), (_, at))| s == v && at != s)
            .map(|((s, _), (_, at))| (s.clone(), at.clone()))
            .collect();
        if free.is_empty() || !self.branch.conditions.is_empty() || !self.branch.within.is_empty() {
            return Ok(false);
        }
        for (s, forbidden) in &self.branch.excluded {
            let at = get(&point.sol, s).unwrap_or(s);
            if is_opaque(at)
                || !is_false(&c.contains_new(at, &c.subs_dict(forbidden, &free)?, true)?)
            {
                return Ok(false);
            }
        }
        for ((s, v), (_, at)) in self.sol.iter().zip(&point.sol) {
            if s == v {
                continue;
            }
            if free.iter().any(|(f, at)| is_opaque(at) && has(v, f)) {
                return Ok(false);
            }
            if is_opaque(v) || is_opaque(at) {
                if v != at {
                    return Ok(false);
                }
                continue;
            }
            let v = c.subs_dict(v, &free)?;
            if !equal_values(c, &v, at) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// The answer: tuples of values, or sets of points when a branch carries a
/// condition no single value can express.
fn collect(c: &Context, system: &System<'_>, found: Vec<Found>, exclude: &[Expr]) -> Result<Expr> {
    let mut processed = vec![];
    for Found { sol, branch } in found {
        // `p != 0` says which values an unknown can't have, like the
        // denominators do.
        let mut exclude = exclude.to_vec();
        let mut conditions = vec![];
        for condition in branch.conditions.iter().flat_map(conjuncts) {
            match condition.node() {
                Node::Compound(Compound::Unequality, sides) if sides.iter().all(is_expr) => {
                    exclude.push(c.sub(&sides[0], &sides[1])?);
                }
                _ => conditions.push(condition),
            }
        }
        let Some(mut restrictions) = c.nonlinear_exclusions(&sol, &exclude, &system.unknowns)?
        else {
            continue;
        };
        restrictions.conditions.extend(conditions);
        for (symbol, forbidden) in &branch.excluded {
            let forbidden = branch.apply(c, forbidden)?.unwrap_or(forbidden.clone());
            if let Some((_, existing)) = restrictions
                .complements
                .iter_mut()
                .find(|(s, _)| s == symbol)
            {
                *existing = c.union2(existing, &forbidden)?;
            } else {
                restrictions.complements.push((symbol.clone(), forbidden));
            }
        }
        let mut within: Sol = vec![];
        for (symbol, allowed) in &branch.within {
            let allowed = branch.apply(c, allowed)?.unwrap_or(allowed.clone());
            match within.iter_mut().find(|(s, _)| s == symbol) {
                Some((_, existing)) => *existing = c.intersect2(existing, &allowed)?,
                None => within.push((symbol.clone(), allowed)),
            }
        }
        if let Some(restricted) = restrict(c, &sol, &within, &restrictions)? {
            processed.push((sol, within, restrictions, restricted));
        }
    }
    if processed
        .iter()
        .any(|(_, _, r, _)| !r.conditions.is_empty())
    {
        let mut sets = vec![];
        for (sol, within, restrictions, _) in processed {
            sets.push(c.nonlinear_branch_set(&sol, &system.unknowns, &within, &restrictions)?);
        }
        return c.set_union(sets, true);
    }
    let tuples = processed
        .into_iter()
        .map(|(.., sol)| c.tuple_(sol.into_iter().map(|(_, v)| v).collect()))
        .collect();
    c.finite_set(tuples, true)
}

/// The parts of an `And`, or the condition itself.
fn conjuncts(condition: &Expr) -> Vec<Expr> {
    match condition.node() {
        Node::Compound(Compound::And, parts) => parts.to_vec(),
        _ => vec![condition.clone()],
    }
}

/// The values cut down to the sets they must and must not lie in, or `None`
/// when nothing is left.
fn restrict(
    c: &Context,
    sol: &Sol,
    within: &Sol,
    restrictions: &Restrictions,
) -> Result<Option<Sol>> {
    let mut out = vec![];
    for (symbol, value) in sol {
        let allowed = get(within, symbol);
        let forbidden = get(&restrictions.complements, symbol);
        if allowed.is_none() && forbidden.is_none() {
            out.push((symbol.clone(), value.clone()));
            continue;
        }
        let mut set = if crate::set_node::is_set(value) {
            value.clone()
        } else {
            c.finite_set(vec![value.clone()], true)?
        };
        if let Some(allowed) = allowed {
            set = c.set_intersection(vec![set, allowed.clone()], true)?;
        }
        if let Some(forbidden) = forbidden {
            set = c.set_complement(&set, forbidden, true)?;
        }
        if set_kind(&set) == Some(Compound::EmptySet) {
            return Ok(None);
        }
        let value = if is_finiteset(&set) && c.elements(&set).len() == 1 {
            c.elements(&set)[0].clone()
        } else {
            set
        };
        out.push((symbol.clone(), value));
    }
    Ok(Some(out))
}
