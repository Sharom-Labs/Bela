//! `nth_algebraic`, `factorable` and `nth_order_reducible`: the solvers
//! that reduce the ODE to algebra or to simpler ODEs.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::Matched;
use crate::expr::{Context, Expr, Node};
use crate::function::{FunctionDef, FunctionHead};
use crate::ode::dsolve::dsolve_default;
use crate::ode::hints::Hint;
use crate::ode::problem::OdeProblem;
use crate::ode::util::*;
use crate::solve::SolveFlags;
use crate::{Error, Result};

/// `NthAlgebraic._get_diffx(var)`: a function standing for `d/dvar` whose
/// inverse integrates (adding an arbitrary constant).
struct Diffx {
    var: Expr,
}

impl FunctionDef for Diffx {
    fn is_native(&self) -> bool {
        true
    }

    fn inverse(&self, ctx: &Context, rhs: &Expr) -> Option<Result<Expr>> {
        Some((|| {
            let i = integral(ctx, rhs, &self.var)?;
            Ok(a2(ctx, &i, &dummy(ctx, "C")))
        })())
    }
}

thread_local! {
    /// `NthAlgebraic._matches()`'s solutions by `(eq, func, var)`:
    /// `classify_ode` runs again for each `dsolve`, `checkodesol` and
    /// `classify_ode` call on the same ODE.
    static NTH_ALGEBRAIC: crate::build::memo::Memo<(), Result<Option<Vec<Expr>>>> =
        Default::default();
}

/// Empty the `nth_algebraic` memo.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&NTH_ALGEBRAIC);
}

pub(super) fn nth_algebraic_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    let key = c.tuple_(vec![p.eq.clone(), p.func.clone(), p.sym.clone()]);
    // An answer with a new `Dummy` (an integration constant) isn't stored:
    // SymPy makes a new one each time.
    crate::build::memo::memoized_if(
        &NTH_ALGEBRAIC,
        1024,
        c,
        &key,
        (),
        || nth_algebraic_solutions(p),
        |r| match r {
            Ok(Some(v)) => !bela_solvers::util::has_new_dummies(&key, v),
            _ => true,
        },
    )
    .map(|r| r.map(Matched::Solutions))
}

fn nth_algebraic_solutions(p: &OdeProblem) -> Result<Option<Vec<Expr>>> {
    let c = &p.c;
    let var = &p.sym;
    let func = &p.func;
    let diffx = FunctionHead::new("diffx", None, &[], Box::new(Diffx { var: var.clone() }))?;
    // replace(eq, var): Derivative(e, (v, n), ...) -> diffx(diffx(...e))
    let subs_eqn = c.replace_walk(&p.eq, true, &mut |n| {
        if !is_derivative(n) {
            return Ok(None);
        }
        let mut toreplace = n.args()[0].clone();
        for (v, k) in variable_count(n) {
            let k = k.as_number().and_then(num_to_i64).unwrap_or(1);
            for _ in 0..k {
                toreplace = if v == *var {
                    c.apply(&diffx, std::slice::from_ref(&toreplace))?
                } else {
                    c.derivative_(&toreplace, vec![(v.clone(), c.one())], true)?
                };
            }
        }
        Ok(Some(toreplace))
    })?;
    let flags = SolveFlags {
        simplify: Some(false),
        ..crate::ode::branches::unchecked(&p.eq, func)
    };
    let solns = solve_for(c, &subs_eqn, func, flags)?;
    let mut out = vec![];
    for s in solns {
        let un = c.replace_walk(&s, true, &mut |n| match n.node() {
            Node::Apply(h, a) if h.id() == diffx.id() => Ok(Some(c.derivative_(
                &a[0],
                vec![(var.clone(), c.one())],
                true,
            )?)),
            _ => Ok(None),
        })?;
        out.push(eq(c, func, &simplify(c, &un)?)?);
    }
    Ok((!out.is_empty()).then_some(out))
}

/// Finite on finite values of the independent variable. Do not treat an
/// exponential as a removable unit if its argument has a possible pole.
fn finite_on_finite_variable(e: &Expr, x: &Expr) -> bool {
    e == x
        || crate::assume::facts(e).finite() == Some(true)
        || match e.node() {
            Node::Add(_) | Node::Mul(_) | Node::Func(crate::expr::Func::Exp, _) => {
                e.args().iter().all(|a| finite_on_finite_variable(a, x))
            }
            Node::Pow([b, n]) => {
                n.as_number().and_then(num_to_i64).is_some_and(|i| i > 0)
                    && finite_on_finite_variable(b, x)
            }
            _ => false,
        }
}

fn is_ode_unit(e: &Expr, p: &OdeProblem) -> bool {
    if has(e, &p.func) || !crate::assume::commutes(e) {
        return false;
    }
    let facts = crate::assume::facts(e);
    if facts.finite() == Some(true) && facts.zero() == Some(false) {
        return true;
    }
    match e.node() {
        Node::Func(crate::expr::Func::Exp, args) => finite_on_finite_variable(&args[0], &p.sym),
        Node::Mul(_) => e.args().iter().all(|a| is_ode_unit(a, p)),
        Node::Pow([base, n]) => {
            n.as_number().and_then(num_to_i64).is_some() && is_ode_unit(base, p)
        }
        _ => false,
    }
}

/// Remove structural common units without expanding the residual or
/// introducing fractional powers of exponentials. In particular, prefer
/// the original equation to rebuilding it from a cleared numerator.
fn strip_units(p: &OdeProblem, equation: &Expr) -> Expr {
    fn factors(e: &Expr) -> &[Expr] {
        if is_mul(e) {
            e.args()
        } else {
            std::slice::from_ref(e)
        }
    }
    let c = &p.c;
    if is_mul(equation) {
        return c.mul_(
            factors(equation)
                .iter()
                .filter(|f| !is_ode_unit(f, p))
                .cloned()
                .collect(),
        );
    }
    let Node::Add(ts) = equation.node() else {
        return equation.clone();
    };
    let common: Vec<_> = factors(&ts[0])
        .iter()
        // With an unevaluated product a factor can occur more than once.
        // Leave that factor alone rather than canceling unequal powers.
        .filter(|f| {
            ts.iter()
                .all(|t| factors(t).iter().filter(|a| *a == *f).take(2).count() == 1)
                && is_ode_unit(f, p)
        })
        .collect();
    if common.is_empty() {
        return equation.clone();
    }
    c.add_(
        ts.iter()
            .map(|t| {
                c.mul_(
                    factors(t)
                        .iter()
                        .filter(|f| !common.contains(f))
                        .cloned()
                        .collect(),
                )
            })
            .collect(),
    )
}

pub(super) fn factorable_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    let eq_orig = &p.eq;
    let fx = &p.func;
    // Factoring must reduce multiplicity or remove a dependent denominator.
    // Mere rescaling (especially with Floats) is not recursive progress.
    let (numerator, denominator) = numer_denom(c, eq_orig);
    let (content, factors) = c.factor_list(&numerator, &[])?;
    let total = c.add_(
        factors
            .iter()
            .map(|(_, multiplicity)| multiplicity.expr(c))
            .collect(),
    );
    let comparison = c.relational(crate::Compound::StrictGreaterThan, &total, &c.one())?;
    let repeated = if is_true(&comparison) {
        true
    } else if is_false(&comparison) {
        false
    } else {
        return Err(Error::RelationalTruth(comparison));
    };
    let dependent_denominator = has(&denominator, fx);
    if !dependent_denominator && is_ode_unit(&content, p) {
        let mut dependent = factors.iter().filter(|(factor, _)| has(factor, fx));
        if dependent.next().is_some_and(|(_, n)| n.expr(c).is_one())
            && dependent.next().is_none()
            && factors.iter().all(|(f, _)| has(f, fx) || is_ode_unit(f, p))
        {
            let normalized = strip_units(p, eq_orig);
            if repeated || normalized != *eq_orig {
                return Ok(Some(Matched::Unsplit(normalized)));
            }
        }
    }
    if repeated || dependent_denominator {
        let equations = factors
            .into_iter()
            .filter(|(factor, _)| has(factor, fx))
            .map(|(factor, _)| strip_units(p, &factor))
            .collect();
        return Ok(Some(Matched::Equations(equations)));
    }

    // #27686 removed derivative inversion altogether, losing e.g.
    // exp(f') - f**2 = 0. A nonlinear first derivative -> explicit first
    // derivative is genuine structural progress, unlike a scaled affine ODE.
    if p.order() != 1 {
        return Ok(None);
    }
    let df = p.df(1)?;
    if !has(&numerator, &df) {
        return Ok(None);
    }
    let affine = affine_in(&numerator, &df);
    if affine
        && (!coeff(c, eq_orig, &df).is_one() || has(&subs(c, &numerator, &df, &dummy_anon(c))?, fx))
    {
        // Only an already-explicit, function-independent derivative may
        // use the direct algebraic fallback. Normalizing an affine
        // coefficient (2*df + 1, or a Float rescaling) is not progress.
        return Ok(None);
    }
    let roots = solve_list(
        c,
        &numerator,
        &df,
        crate::ode::branches::unchecked(&numerator, fx),
    )?;
    // Do not recursively dispatch a still-implicit derivative equation.
    if roots.is_empty() || roots.iter().any(|r| has(r, &df)) {
        return Ok(None);
    }
    let equations: Vec<_> = roots.iter().map(|r| sub(c, &df, r)).collect();
    if !affine {
        return Ok(Some(Matched::Equations(equations)));
    }

    // An already explicit, function-independent derivative (e.g. the Float
    // quartic in fact_17) has no recursive progress to make. Preserve the
    // old algebraic coverage by integrating directly, never via dsolve.
    if equations.len() != 1 || equations[0] == *eq_orig {
        return Ok(None);
    }
    // Match the explicit equation in default solver-map order, but exclude
    // Factorable itself: affine normalization must never recursively re-enter
    // this matcher. Forcing terms can match a constant-coefficient solver
    // before NthAlgebraic, which also preserves upstream's constant form.
    let explicit = expand(c, &equations[0])?;
    let direct = OdeProblem::new(c, &explicit, fx, &p.sym, p.prep);
    for &hint in crate::ode::hints::SOLVER_MAP {
        if hint == Hint::Factorable {
            continue;
        }
        if let Some(matched) = super::try_match(&direct, hint)? {
            let solutions = super::general_solution(&direct, hint, &matched, true)?;
            return Ok(Some(Matched::Solutions(solutions)));
        }
    }
    Ok(None)
}

/// A structural affine test: df may occur in sums, and in at most one
/// factor of each product, but never under a power/function/other node.
/// Inversion below removes every such nonlinear context in one step.
fn affine_in(e: &Expr, df: &Expr) -> bool {
    if e == df || !has(e, df) {
        return true;
    }
    if is_add(e) {
        return e.args().iter().all(|a| affine_in(a, df));
    }
    if is_mul(e) {
        let dependent: Vec<_> = e.args().iter().filter(|a| has(a, df)).collect();
        return dependent.len() == 1 && affine_in(dependent[0], df);
    }
    false
}

pub(super) fn reducible_match(p: &OdeProblem) -> Result<Option<Matched>> {
    let c = &p.c;
    let eq = p.eq_preprocessed()?;
    let func = &p.func;
    let x = &p.sym;
    let mut ords = vec![];
    for d in derivatives(&eq) {
        let vc = variable_count(&d);
        if d.args()[0] == *func && vc.len() == 1 && vc[0].0 == *x {
            if let Some(n) = vc[0].1.as_number().and_then(num_to_i64) {
                ords.push(n as usize);
            }
        }
    }
    if ords.len() < 2 {
        return Ok(None);
    }
    let smallest = *ords.iter().min().unwrap();
    let dd = dummy_anon(c);
    if has(&subs(c, &eq, &p.df(smallest)?, &dd)?, func) {
        return Ok(None);
    }
    Ok(Some(Matched::Reducible { smallest }))
}

pub(super) fn solution(p: &OdeProblem, hint: Hint, m: &Matched) -> Result<Vec<Expr>> {
    let c = &p.c;
    match (hint, m) {
        (Hint::NthAlgebraic | Hint::Factorable, Matched::Solutions(s)) => Ok(s.clone()),
        (Hint::Factorable, Matched::Unsplit(equation)) => dsolve_default(c, equation, &p.func),
        (Hint::Factorable, Matched::Equations(eqns)) => {
            let mut sols = vec![];
            let mut unsolved = false;
            for e in eqns {
                match dsolve_default(c, e, &p.func) {
                    Ok(s) => sols.extend(s),
                    Err(Error::NotImplemented(_)) => unsolved = true,
                    Err(e) => return Err(e),
                }
            }
            if unsolved {
                // Without the other factors, false solutions don't show that
                // there are none.
                sols = crate::ode::branches::without_false(c, &p.eq, &p.func, sols).solutions;
            }
            if sols.is_empty() {
                // No factor holds the function (exp(f' - x)): SymPy's
                // `str(eq)` of the loop variable is an UnboundLocalError
                // there (1.14 fails earlier comparing the exponent with 1);
                // a SymPy bug, so the original equation is named instead.
                return not_impl(format!(
                    "The given ODE {} cannot be solved by the factorable method",
                    sstr(eqns.last().unwrap_or(&p.eq))
                ));
            }
            Ok(sols)
        }
        (Hint::NthOrderReducible, Matched::Reducible { smallest }) => {
            let eq = &p.eq;
            let x = &p.sym;
            let names: Vec<String> = applied_undefs(eq)
                .iter()
                .map(|a| head(a).unwrap().name().to_string())
                .collect();
            let g = loop {
                let d = dummy_anon(c);
                let name = match d.node() {
                    Node::Symbol(s) => s.name().to_string(),
                    _ => unreachable!(),
                };
                if !names.contains(&name) {
                    break FunctionHead::undefined(&name, &[])?;
                }
            };
            let gx = c.apply(&g, std::slice::from_ref(x))?;
            let w = p.df(*smallest)?;
            let geq = subs(c, eq, &w, &gx)?;
            let gsol = dsolve_default(c, &geq, &gx)?;
            let mut fsol = vec![];
            for gsoli in gsol {
                let s = dsolve_default(c, &subs(c, &gsoli, &gx, &w)?, &p.func)?;
                fsol.extend(s);
            }
            Ok(fsol)
        }
        _ => unreachable!("mismatched solver data"),
    }
}

#[cfg(test)]
mod normalized_fallback_tests {
    use super::*;

    #[test]
    fn factorable_algebraic_fallback_uses_explicit_sum_not_grouped_forcing() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let parse = |text| bela_parsing::sympy::parse_expr(&c, text).unwrap();
        let x = c.symbol("x");
        let fx = parse("f(x)");
        let forcing = parse("(C1+C2*x)*sin(x)+(C3+C4*x)*cos(x)");
        let equation = c.sub(&c.diff1(&fx, &x).unwrap(), &forcing).unwrap();
        let expected = parse("-C1*cos(x)-C2*x*cos(x)+C2*sin(x)+C3*sin(x)+C4*x*sin(x)+C4*cos(x)+C5");
        let expanded = expand(&c, &equation).unwrap();
        assert_eq!(
            dsolve_default(&c, &expanded, &fx).unwrap(),
            vec![eq(&c, &fx, &expected).unwrap()]
        );
        assert_eq!(
            dsolve_default(&c, &equation, &fx).unwrap(),
            vec![eq(&c, &fx, &expected).unwrap()]
        );
    }
}
