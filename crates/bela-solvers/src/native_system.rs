//! Complete multi-unknown answers for small exact systems. Never infer an
//! identity in the symbols the caller did not ask to solve for.

use crate::prelude::SolveContext as _;
use num_traits::{ToPrimitive, Zero};
use bela_core::assume::{Fact, ask};
use bela_core::{Compound, Context, Error, Expr, Node, Result};
use bela_result_checkers::{SolvingDomain, Verdict, check_solve_set, solving_domain};
use bela_sets::prelude::*;

const WIDTH: usize = 6;
const MAX_BRANCHES: usize = 64;

pub struct SystemSolution {
    pub equations: Vec<Expr>,
    pub free_unknowns: Vec<Expr>,
    /// Each row is in the caller's unknown order. An infinite answer has one
    /// row, with each free unknown written as itself.
    pub rows: Vec<Vec<Expr>>,
    pub solution_set: Expr,
    pub domain: Expr,
}

fn unsupported() -> Error {
    Error::NoConvergence("could not prove a complete solution family for this system".into())
}

fn complex_unknown(e: &Expr) -> bool {
    let Node::Symbol(s) = e.node() else {
        return false;
    };
    match s.declared_domain() {
        // A native declaration carries many projected facts, but its exact
        // domain, not that projection, determines where solving is valid.
        Some(d) => matches!(d.node(), Node::Compound(Compound::Complexes, _)),
        None => solving_domain(e) == Some(SolvingDomain::Complex),
    }
}

fn scalar_symbol(e: &Expr) -> bool {
    complex_unknown(e)
        || (matches!(e.node(), Node::Symbol(s) if s.subclass().is_none()
        && !s.is_wild() && !s.is_wild_function() && s.custom_assumptions().is_empty())
            && ask(e, Fact::Complex) == Some(true)
            && ask(e, Fact::Finite) == Some(true))
}

fn rational(e: &Expr) -> Option<num_rational::BigRational> {
    let Node::Number(n) = e.node() else {
        return None;
    };
    n.is_exact().then(|| n.to_big_rational()).flatten()
}

// Bound traversal, degree and expansion before doing polynomial arithmetic.
// The grammar excludes poles, floats and noncommutative values.
fn shape(e: &Expr, fuel: &mut usize) -> Option<(usize, u32)> {
    *fuel = fuel.checked_sub(1)?;
    let (terms, degree) = match e.node() {
        Node::Number(_) => {
            let q = rational(e)?;
            (q.numer().bits().max(q.denom().bits()) <= 256).then_some((1, 0))?
        }
        Node::Symbol(_) if scalar_symbol(e) => (1, 1),
        Node::Add(args) => args.iter().try_fold((0usize, 0u32), |(n, d), a| {
            let (count, degree) = shape(a, fuel)?;
            Some((n.checked_add(count)?, d.max(degree)))
        })?,
        Node::Mul(args) => args.iter().try_fold((1usize, 0u32), |(n, d), a| {
            let (count, degree) = shape(a, fuel)?;
            Some((n.checked_mul(count)?, d.checked_add(degree)?))
        })?,
        Node::Pow([base, exponent]) => {
            let q = rational(exponent)?;
            let n = q.is_integer().then(|| q.numer().to_u32()).flatten()?;
            (n <= 8).then_some(())?;
            let (count, degree) = shape(base, fuel)?;
            (count.checked_pow(n)?, degree.checked_mul(n)?)
        }
        _ => return None,
    };
    (terms <= 128 && degree <= 8).then_some((terms, degree))
}

fn polynomial(c: &Context, e: &Expr) -> Result<Expr> {
    shape(e, &mut 512).ok_or_else(unsupported)?;
    let e = c.expand(e)?;
    shape(&e, &mut 512).ok_or_else(unsupported)?;
    Ok(e)
}

fn nonzero_rational(e: &Expr) -> bool {
    rational(e).is_some_and(|q| !q.is_zero())
}

struct Rows {
    free: Vec<Expr>,
    values: Vec<Vec<Expr>>,
}

// Only divide by an exact nonzero rational. Each row operation is reversible
// for every parameter value, not just for a generic fiber. Search the whole
// trailing block: in a*x + b - 3*x - 5, b is the unconditional pivot.
fn affine(c: &Context, eqs: &[Expr], xs: &[Expr]) -> Result<Rows> {
    let mut rows = eqs
        .iter()
        .map(|e| c.linear_coeffs(e, xs).ok_or_else(unsupported))
        .collect::<Result<Vec<_>>>()?;
    let zero = c.zero();
    let n = xs.len();
    let mut pivots = Vec::new();
    while pivots.len() < rows.len() {
        let k = pivots.len();
        let Some((col, row)) = (0..n).filter(|col| !pivots.contains(col)).find_map(|col| {
            (k..rows.len())
                .find(|&row| nonzero_rational(&rows[row][col]))
                .map(|row| (col, row))
        }) else {
            break;
        };
        rows.swap(k, row);
        let divisor = rows[k][col].clone();
        let pivot = rows[k]
            .iter()
            .map(|v| polynomial(c, &c.div(v, &divisor)?))
            .collect::<Result<Vec<_>>>()?;
        rows[k] = pivot.clone();
        for (i, row) in rows.iter_mut().enumerate() {
            let scale = row[col].clone();
            if i == k || scale == zero {
                continue;
            }
            for (entry, p) in row.iter_mut().zip(&pivot) {
                *entry = polynomial(c, &c.sub(entry, &c.mul([scale.clone(), p.clone()])?)?)?;
            }
        }
        pivots.push(col);
    }
    let trailing = &rows[pivots.len()..];
    if trailing
        .iter()
        .any(|row| row[..n].iter().all(|v| v == &zero) && nonzero_rational(&row[n]))
    {
        return Ok(Rows {
            free: vec![],
            values: vec![],
        });
    }
    // Remaining symbolic equations can change rank or consistency. Never
    // present a generic answer in place of this missing case split.
    if trailing.iter().flatten().any(|v| v != &zero) {
        return Err(unsupported());
    }

    let mut values = xs.to_vec();
    for (row, &col) in rows.iter().zip(&pivots) {
        let expr = c.add(
            row[..n]
                .iter()
                .zip(xs)
                .enumerate()
                .filter(|(i, _)| !pivots.contains(i))
                .map(|(_, (a, x))| c.mul([a.clone(), x.clone()]))
                .collect::<Result<Vec<_>>>()?,
        )?;
        values[col] = polynomial(c, &c.neg(&c.add([expr, row[n].clone()])?)?)?;
    }
    Ok(Rows {
        free: (0..n)
            .filter(|i| !pivots.contains(i))
            .map(|i| xs[i].clone())
            .collect(),
        values: vec![values],
    })
}

// Eliminate a coordinate with a constant pivot even if the remaining
// coordinates occur nonlinearly. The replacement is an equivalence, not a
// generic solve: the pivot can never be zero at a parameter value.
fn eliminate(c: &Context, eqs: &[Expr], xs: &[Expr], work: &mut usize) -> Result<Rows> {
    *work = work.checked_sub(1).ok_or_else(unsupported)?;
    match affine(c, eqs, xs) {
        Ok(rows) => return Ok(rows),
        Err(Error::NoConvergence(_)) => (),
        Err(e) => return Err(e),
    }
    for (i, x) in xs.iter().enumerate() {
        for (j, equation) in eqs.iter().enumerate() {
            let Some([pivot, offset]) = c
                .linear_coeffs(equation, std::slice::from_ref(x))
                .and_then(|row| <[Expr; 2]>::try_from(row).ok())
            else {
                continue;
            };
            if !nonzero_rational(&pivot) {
                continue;
            }
            let value = polynomial(c, &c.div(&c.neg(&offset)?, &pivot)?)?;
            let reduced = substitute(c, eqs, j, x, &value)?;
            let mut remaining = xs.to_vec();
            remaining.remove(i);
            let mut answer = eliminate(c, &reduced, &remaining, work)?;
            for row in &mut answer.values {
                let bindings = remaining
                    .iter()
                    .cloned()
                    .zip(row.iter().cloned())
                    .collect::<Vec<_>>();
                let restored = polynomial(c, &c.replace_free(&value, &bindings)?)?;
                row.insert(i, restored);
            }
            return Ok(answer);
        }
    }
    finite_branches(c, eqs, xs, work)
}

fn substitute(c: &Context, eqs: &[Expr], omit: usize, x: &Expr, value: &Expr) -> Result<Vec<Expr>> {
    let binding = [(x.clone(), value.clone())];
    eqs.iter()
        .enumerate()
        .filter(|(j, _)| *j != omit)
        .map(|(_, e)| polynomial(c, &c.replace_free(e, &binding)?))
        .collect()
}

// Use a scalar producer only when an independent root-set checker certifies
// *all* roots. Never erase a branch that could not be solved completely.
fn finite_branches(c: &Context, eqs: &[Expr], xs: &[Expr], work: &mut usize) -> Result<Rows> {
    let (j, i) = eqs
        .iter()
        .enumerate()
        .find_map(|(j, e)| {
            let vars = c.free_symbols(e);
            (vars.len() == 1).then_some(())?;
            Some((j, xs.iter().position(|x| vars.contains(x))?))
        })
        .ok_or_else(unsupported)?;
    let x = &xs[i];
    // The checker expects an unrestricted solving symbol. Replace the
    // admitted complex declaration by a fresh, unrestricted symbol.
    let t = c.dummy(Some("solve"), &[], None)?;
    let residual = c.replace_free(&eqs[j], &[(x.clone(), t.clone())])?;
    let roots = c.vsolve(&residual, &t)?;
    if !matches!(
        check_solve_set(&residual, &t, &roots),
        Verdict::Complete { .. }
    ) || !roots.iter().all(|r| rational(r).is_some())
    {
        return Err(unsupported());
    }
    let mut remaining = xs.to_vec();
    remaining.remove(i);
    let mut merged = Rows {
        free: vec![],
        values: vec![],
    };
    for root in roots {
        let reduced = substitute(c, eqs, j, x, &root)?;
        let mut branch = eliminate(c, &reduced, &remaining, work)?;
        if branch.values.is_empty() {
            continue;
        }
        if !merged.values.is_empty() && (!merged.free.is_empty() || !branch.free.is_empty()) {
            // The current one-family carrier cannot represent a union
            // involving an infinite branch; don't silently drop it.
            return Err(unsupported());
        }
        for row in &mut branch.values {
            row.insert(i, root.clone());
        }
        merged.free = branch.free;
        merged.values.extend(branch.values);
    }
    Ok(merged)
}

pub fn solve(c: &Context, input: &[Expr], unknowns: &[Expr]) -> Result<SystemSolution> {
    if !(1..=WIDTH).contains(&input.len()) || !(2..=WIDTH).contains(&unknowns.len()) {
        return Err(Error::InvalidArgument(
            "system solve takes 1 to 6 equations and 2 to 6 unknowns".into(),
        ));
    }
    if unknowns
        .iter()
        .enumerate()
        .any(|(i, x)| !matches!(x.node(), Node::Symbol(_)) || unknowns[..i].contains(x))
    {
        return Err(Error::InvalidArgument(
            "solve unknowns must be distinct symbols".into(),
        ));
    }
    if !unknowns.iter().all(complex_unknown) {
        return Err(unsupported());
    }
    let equations = input
        .iter()
        .map(|e| {
            if let Node::Compound(Compound::Equality, sides) = e.node() {
                let [l, r] = sides.as_ref() else {
                    return Err(unsupported());
                };
                // Admit the two sides before subtracting: a cancellation
                // must not hide a pole in either side of an input equation.
                shape(l, &mut 512).ok_or_else(unsupported)?;
                shape(r, &mut 512).ok_or_else(unsupported)?;
                Ok((e.clone(), polynomial(c, &c.sub(l, r)?)?))
            } else {
                let residual = polynomial(c, e)?;
                Ok((
                    c.intern(Node::Compound(
                        Compound::Equality,
                        vec![e.clone(), c.zero()].into(),
                    )),
                    residual,
                ))
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let (equations, residuals): (Vec<_>, Vec<_>) = equations.into_iter().unzip();
    let mut branches = MAX_BRANCHES;
    let Rows { free, mut values } = eliminate(c, &residuals, unknowns, &mut branches)?;
    // Independent of elimination: substitute each entire symbolic tuple in
    // the original equations. This proves the family, not a set of samples.
    for row in &values {
        let bindings = unknowns
            .iter()
            .cloned()
            .zip(row.iter().cloned())
            .collect::<Vec<_>>();
        for e in input {
            let at = c.replace_free(e, &bindings)?;
            let residual = match at.node() {
                Node::Compound(Compound::Equality, sides) => c.sub(&sides[0], &sides[1])?,
                Node::Special(bela_core::Special::True) => c.zero(),
                _ => at,
            };
            if polynomial(c, &residual)? != c.zero() {
                return Err(unsupported());
            }
        }
    }
    values.sort_by_cached_key(|row| bela_core::order::sort_key(&c.tuple_(row.clone())));
    values.dedup();
    let complex = c.set_raw(Compound::Complexes, vec![]);
    let domain = c.product_set(vec![complex.clone(); unknowns.len()])?;
    let solution_set = if free.is_empty() {
        c.finite_set(
            values.iter().map(|row| c.tuple_(row.clone())).collect(),
            true,
        )?
    } else {
        let lambda = c.lambda_new(&c.tuple_(free.clone()), &c.tuple_(values[0].clone()))?;
        c.imageset_new(&lambda, vec![complex; free.len()])?
    };
    Ok(SystemSolution {
        equations,
        free_unknowns: free,
        rows: values,
        solution_set,
        domain,
    })
}
