//! Linear systems that can't be solved for the highest derivatives of all
//! functions: some equations have no derivatives, or their combinations have
//! none. (Differential-algebraic systems.)
//!
//! A linear system is a matrix of polynomials in the operator `D = d/dt`,
//! whose coefficients are functions of `t`. Adding `a(t)*D**k` times one row to
//! another doesn't change the solutions. As in the reduction to a Gröbner
//! basis, that is done until the leading terms (of the highest order, the last
//! function first) of all rows are of different functions, and no row has a
//! derivative that the leading term of another can take away. Each function
//! then has its own equation, for its derivative of an order that is the lowest
//! possible, and the sum of these orders is the number of free constants.
use super::*;
use crate::ode::branches::{never_equal, seems_zero, vanishes_somewhere};
use crate::ode::residual::proves_zero;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// The work to reduce a system.
const WORK: u64 = 4_000_000;

/// The most derivatives taken of one equation, so that the binomials and their
/// products fit in 64 bits.
const SHIFT: usize = 61;

/// `sum(coefficients[j][k] * D**k * funcs[j]) = rest`.
struct Row {
    coefficients: Vec<Vec<Expr>>,
    rest: Expr,
}

/// A term `D**order * funcs[index]`; the order of the terms is that of the
/// fields.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Term {
    order: usize,
    index: usize,
}

/// A coefficient in one form, zero if it is seen to be.
fn plain(c: &Context, e: &Expr) -> Result<Expr> {
    if e.is_zero() || crate::assume::is_number(e) && e.as_number().is_some() {
        return Ok(e.clone());
    }
    let short = crate::ode::util::cancel(c, e)?;
    Ok(if proves_zero(c, &short) {
        c.zero()
    } else {
        short
    })
}

/// Refuse to divide by what can be zero without a proof.
fn divisor(c: &Context, e: &Expr) -> Result<()> {
    if seems_zero(c, e) {
        return not_impl("It isn't decided whether a coefficient of the system is zero.");
    }
    Ok(())
}

impl Row {
    fn terms(&self) -> impl Iterator<Item = Term> + '_ {
        self.coefficients
            .iter()
            .enumerate()
            .flat_map(|(index, of)| (0..of.len()).map(move |order| Term { order, index }))
            .filter(|t| !self.at(*t).is_zero())
    }

    fn at(&self, term: Term) -> &Expr {
        &self.coefficients[term.index][term.order]
    }

    fn leading(&self) -> Option<Term> {
        self.terms().max()
    }

    /// Take the term `at` away with the row `by`, whose leading term is
    /// `leading`.
    fn reduce(&mut self, c: &Context, at: Term, by: &Row, leading: Term, t: &Expr) -> Result<()> {
        bela_core::interrupt::check_work()?;
        divisor(c, by.at(leading))?;
        let factor = div(c, self.at(at), by.at(leading));
        let shift = at.order - leading.order;
        if shift > SHIFT {
            return not_impl("The orders of the equations are too far apart.");
        }
        // `factor * D**shift * (a*D**k)`, by the rule of Leibniz.
        for (mine, theirs) in self.coefficients.iter_mut().zip(&by.coefficients) {
            for (k, a) in theirs.iter().enumerate().filter(|(_, a)| !a.is_zero()) {
                let mut slope = a.clone();
                let mut choose = 1i64;
                for j in 0..=shift {
                    let order = k + shift - j;
                    if mine.len() <= order {
                        mine.resize(order + 1, c.zero());
                    }
                    let part = mul(c, vec![int(c, choose), factor.clone(), slope.clone()]);
                    mine[order] = plain(c, &sub(c, &mine[order], &part))?;
                    choose = choose * (shift - j) as i64 / (j + 1) as i64;
                    slope = diff(c, &slope, t)?;
                }
            }
        }
        self.coefficients[at.index][at.order] = c.zero();
        let rest = m2(c, &factor, &diffn(c, &by.rest, t, shift)?);
        self.rest = plain(c, &sub(c, &self.rest, &rest))?;
        Ok(())
    }
}

/// The equations as rows; `None` if they aren't linear.
fn rows(c: &Context, eqs: &[Expr], funcs: &[Expr], t: &Expr) -> Result<Option<Vec<Row>>> {
    let order = get_func_order(eqs, funcs).into_iter().max().unwrap_or(0);
    let (of_orders, rest) = match linear_ode_to_matrix(c, eqs, funcs, t, order) {
        Ok(found) => found,
        Err(Error::InvalidArgument(m)) if m == ODE_NONLINEAR_ERROR => return Ok(None),
        Err(e) => return Err(e),
    };
    let known = |e: &Expr| !funcs.iter().any(|f| has(e, f));
    if !of_orders.iter().all(|m| m.data.iter().all(known)) || !rest.data.iter().all(known) {
        return Ok(None);
    }
    let mut found = vec![];
    for i in 0..eqs.len() {
        let mut coefficients = vec![];
        for j in 0..funcs.len() {
            let mut of = vec![];
            for (n, matrix) in of_orders.iter().enumerate().rev() {
                let a = matrix.get(i, j);
                // The matrices of the lower orders are on the other side.
                of.push(plain(c, &if n == 0 { a.clone() } else { neg(c, a) })?);
            }
            coefficients.push(of);
        }
        found.push(Row {
            coefficients,
            rest: plain(c, rest.get(i, 0))?,
        });
    }
    Ok(Some(found))
}

/// The system solved for the highest derivatives of its functions, of the
/// lowest possible orders. `None` if it isn't linear, and no equations if it is
/// proved to have no solutions.
pub(super) fn reduced(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
) -> Result<Option<Vec<Expr>>> {
    let (found, used) = bela_par::work::limited(WORK, || reduce_all(c, eqs, funcs, t));
    if used.is_none() {
        let _ = crate::build::take_pending_error();
        return not_impl("The system takes too much work to be solved for its derivatives.");
    }
    found
}

fn reduce_all(c: &Context, eqs: &[Expr], funcs: &[Expr], t: &Expr) -> Result<Option<Vec<Expr>>> {
    let Some(mut rows) = rows(c, eqs, funcs, t)? else {
        return Ok(None);
    };
    // Different functions in all leading terms.
    loop {
        let leading: Vec<Option<Term>> = rows.iter().map(Row::leading).collect();
        if let Some(i) = leading.iter().position(Option::is_none) {
            let rest = &rows[i].rest;
            if free(c, rest).iter().all(|s| s == t) && never_equal(c, rest, &c.zero()) {
                return Ok(Some(vec![]));
            }
            return not_impl("The equations of the system depend on each other.");
        }
        let leading: Vec<Term> = leading.into_iter().flatten().collect();
        let pair = (0..rows.len())
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .find(|&(i, j)| leading[i].index == leading[j].index);
        let Some((i, j)) = pair else { break };
        let (i, j) = if leading[i].order >= leading[j].order {
            (i, j)
        } else {
            (j, i)
        };
        let mut row = rows.swap_remove(i);
        // The last row is now at `i`.
        let j = if j == rows.len() { i } else { j };
        let (at, by) = (row.leading(), rows[j].leading());
        if let (Some(at), Some(by)) = (at, by) {
            row.reduce(c, at, &rows[j], by, t)?;
        }
        rows.push(row);
    }
    let leading: Vec<Term> = rows.iter().filter_map(Row::leading).collect();
    for i in 0..rows.len() {
        loop {
            let next = rows[i]
                .terms()
                .filter_map(|at| {
                    let j = leading.iter().position(|l| l.index == at.index)?;
                    (j != i && leading[j].order <= at.order).then_some((at, j))
                })
                .max();
            let Some((at, j)) = next else { break };
            let mut row = std::mem::replace(
                &mut rows[i],
                Row {
                    coefficients: vec![],
                    rest: c.zero(),
                },
            );
            row.reduce(c, at, &rows[j], leading[j], t)?;
            rows[i] = row;
        }
    }
    let mut solved = vec![];
    for (index, f) in funcs.iter().enumerate() {
        let Some(i) = leading.iter().position(|l| l.index == index) else {
            return not_impl("The equations of the system depend on each other.");
        };
        let (row, first) = (&rows[i], leading[i]);
        divisor(c, row.at(first))?;
        let mut value = vec![row.rest.clone()];
        for term in row.terms().filter(|term| *term != first) {
            let d = diffn(c, &funcs[term.index], t, term.order)?;
            value.push(neg(c, &m2(c, row.at(term), &d)));
        }
        let value = value
            .iter()
            .map(|e| plain(c, &div(c, e, row.at(first))))
            .collect::<Result<_>>()?;
        solved.push(eq(c, &diffn(c, f, t, first.order)?, &add(c, value))?);
    }
    Ok(Some(solved))
}

/// `e` with the functions and their derivatives replaced by their values.
pub(super) fn with_values(c: &Context, e: &Expr, values: &[Expr], t: &Expr) -> Result<Expr> {
    let mut pairs = vec![];
    for s in values {
        let (f, value) = (lhs(s), rhs(s));
        for n in (1..=ode_order(e, &f)).rev() {
            pairs.push((diffn(c, &f, t, n)?, diffn(c, &value, t, n)?));
        }
        pairs.push((f, value));
    }
    xreplace(e, &pairs)
}

/// Solve a system that is solved for the highest derivatives of its functions,
/// or for the functions themselves.
pub(super) fn solve_explicit(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
) -> Result<Vec<Expr>> {
    // These have none of the functions that other equations give without a
    // derivative.
    let (without, with): (Vec<_>, Vec<_>) = eqs
        .iter()
        .zip(funcs)
        .map(|(e, f)| (e.clone(), f.clone()))
        .partition(|(e, f)| lhs(e) == *f);
    let (eqs, funcs): (Vec<_>, Vec<_>) = with.into_iter().unzip();
    let mut solution = if eqs.is_empty() {
        vec![]
    } else {
        match strong_component_solver(c, &eqs, &funcs, t) {
            Ok(Some(s)) => s,
            Ok(None) | Err(Error::NotImplemented(_)) => component_solver(c, &eqs, &funcs, t)?,
            Err(e) => return Err(e),
        }
    };
    let known = solution.clone();
    for (e, f) in &without {
        solution.push(eq(c, f, &with_values(c, &rhs(e), &known, t)?)?);
    }
    Ok(solution)
}

/// Whether an initial condition is about the function.
fn is_about(condition: &Expr, f: &Expr) -> bool {
    let id = |e: &Expr| head(e).map(|h| h.id());
    has_where(condition, |e| is_applied_undef(e) && id(e) == id(f))
}

/// The solution with initial conditions of a system solved for the highest
/// derivatives, in which one function after the other has an equation of its
/// own. The solution for all conditions lacks those that a division loses, as
/// the constant ones. `None` if there are other systems in it, or conditions
/// are missing.
pub(super) fn one_by_one(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
    ics: &[(Expr, Expr)],
) -> Result<Option<Vec<Expr>>> {
    let (without, with): (Vec<_>, Vec<_>) = eqs
        .iter()
        .zip(funcs)
        .map(|(e, f)| (e.clone(), f.clone()))
        .partition(|(e, f)| lhs(e) == *f);
    let (derived, unknowns): (Vec<_>, Vec<_>) = with.into_iter().unzip();
    let mut known = vec![];
    for one in components::component_division(c, &derived, &unknowns, t)?
        .into_iter()
        .flatten()
    {
        let [equation] = one.as_slice() else {
            return Ok(None);
        };
        let Some(f) = applied_undefs(&lhs(equation)).first().cloned() else {
            return Ok(None);
        };
        let equation = with_values(c, equation, &known, t)?;
        let opts = crate::ode::dsolve::OdeOpts {
            n: Some(6),
            ics: ics
                .iter()
                .filter(|(e, _)| is_about(e, &f))
                .cloned()
                .collect(),
            ..Default::default()
        };
        let found = crate::ode::dsolve::dsolve(c, &equation, Some(&f), true, &opts)?;
        let crate::ode::dsolve::DsolveOut::Sols(found) = found else {
            return Ok(None);
        };
        let [solution] = found.as_slice() else {
            return Ok(None);
        };
        // A constant that is left has no condition.
        let new = |e: &Expr| free(c, e).iter().any(|s| s != t && !has(&equation, s));
        if lhs(solution) != f || has(&rhs(solution), &f) || new(&rhs(solution)) {
            return Ok(None);
        }
        known.push(solution.clone());
    }
    let derived = known.clone();
    for (e, f) in &without {
        known.push(eq(c, f, &with_values(c, &rhs(e), &derived, t)?)?);
    }
    // The equations alone give these functions, so their conditions hold or not.
    let given: Vec<(Expr, Expr)> = ics
        .iter()
        .filter(|(e, _)| without.iter().any(|(_, f)| is_about(e, f)))
        .cloned()
        .collect();
    crate::ode::dsolve::constants_from_ics(c, &known, funcs, &[], &given)?;
    Ok((holds(c, eqs, &known, t) == Some(true)).then_some(known))
}

/// Whether the solution is seen to hold in all equations (`Some(true)`), or not
/// to hold in one of them at any point (`Some(false)`).
pub(super) fn holds(c: &Context, eqs: &[Expr], solution: &[Expr], t: &Expr) -> Option<bool> {
    let mut all = Some(true);
    for e in eqs {
        let left = if is_eq(e) {
            sub(c, &lhs(e), &rhs(e))
        } else {
            e.clone()
        };
        let there = with_values(c, &left, solution, t);
        match there.ok().and_then(|e| vanishes_somewhere(c, &e, t)) {
            Some(true) => (),
            Some(false) => return Some(false),
            None => all = None,
        }
    }
    all
}
