//! `nonlinsolve(system, *symbols)` from `sympy/solvers/solveset.py`: the
//! polynomial part of a system through Groebner bases, the rest by
//! `substitution`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::GroebnerBasisContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_sets::prelude::{ConditionContext as _, RootContext as _};
#[allow(unused_imports)]
use bela_simplify::prelude::*;

mod candidates;
pub mod exclusions;
mod impose;
mod periods;
pub mod substitution;

use crate::assume::{Fact, ask, facts};
use crate::build::logic::is_expr;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Number;
use crate::set_node::is_finiteset;
use crate::util::is_symbol;
use bela_polytools::groebner_basis::MonomOrder;

pub use substitution::Sol;

#[derive(Default)]
pub(crate) struct Separated {
    polys: Vec<Expr>,
    nonpolys: Vec<Expr>,
    denominators: Vec<Expr>,
    unrad_changed: Vec<Expr>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NonlinsolveContext {
    /// `nonlinsolve(system, *symbols)` (the symbols already a list).
    fn nonlinsolve(&self, system: &[Expr], symbols: &[Expr]) -> Result<Expr>;
}

impl NonlinsolveContext for crate::Context {
    fn nonlinsolve(&self, system: &[Expr], symbols: &[Expr]) -> Result<Expr> {
        self.check_all(system)?;
        self.check_all(symbols)?;
        if system.is_empty() {
            return Ok(self.empty_set());
        }
        if symbols.is_empty() {
            return Err(Error::Index(
                "Symbols must be given, for which solution of the system is to be found.".into(),
            ));
        }
        // recast_to_symbols
        let mut ordered_syms = symbols.to_vec();
        crate::order::ordered(&mut ordered_syms);
        let mut swap: Vec<(Expr, Expr)> = vec![];
        let mut k = 0;
        for s in &ordered_syms {
            if !is_symbol(s) && !swap.iter().any(|(a, _)| a == s) {
                swap.push((s.clone(), self.dummy(Some(&format!("X{k}")), &[], None)?));
                k += 1;
            }
        }
        if !swap.is_empty() {
            let sys: Vec<Expr> = system
                .iter()
                .map(|e| self.subs_dict(e, &swap))
                .collect::<Result<_>>()?;
            let syms: Vec<Expr> = symbols
                .iter()
                .map(|s| {
                    swap.iter()
                        .find(|(a, _)| a == s)
                        .map_or_else(|| s.clone(), |(_, d)| d.clone())
                })
                .collect();
            // Recasting a compound target may leave the entire equation
            // untouched. When it does, project its roots, rather than treat
            // the target as an unrelated free coordinate.
            if let ([original], [eq], [target], [dummy]) =
                (system, sys.as_slice(), symbols, syms.as_slice())
                && original == eq
                && target != dummy
                && let Some(projected) = project_polynomial_roots(self, eq, target)?
            {
                return Ok(projected);
            }
            if swap.iter().any(|(target, dummy)| {
                let free = self.free_symbols(target);
                sys.iter().any(|eq| {
                    let residual = self.free_symbols(eq);
                    !residual.contains(dummy)
                        && free.iter().any(|s| residual.contains(s))
                        && independent_unknown(self, eq, &syms)
                })
            }) {
                return Err(Error::NotImplemented(
                    "nonlinsolve cannot project the remaining equation onto the expression target"
                        .into(),
                ));
            }
            let soln = self.nonlinsolve(&sys, &syms)?;
            let back: Vec<(Expr, Expr)> =
                swap.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
            return self.subs_simultaneous_pairs(&soln, &back);
        }
        // Let polynomial handling report invalid generators before this
        // check can mistake an invalid problem for an undecided fiber.
        if !symbols
            .iter()
            .any(|s| ask(s, Fact::Commutative) == Some(false))
            && system
                .iter()
                .any(|eq| independent_unknown(self, eq, symbols))
        {
            return conditional_system(self, system, symbols);
        }
        if system.len() == 1 && symbols.len() == 1 {
            // _solveset_work
            let soln = self.solveset(&system[0], &symbols[0], &self.complexes())?;
            // PR #28714: no solutions is not a tuple containing EmptySet.
            if crate::set_node::set_kind(&soln) == Some(Compound::EmptySet) {
                return Ok(soln);
            }
            if is_finiteset(&soln) {
                let t: Vec<Expr> = self
                    .elements(&soln)
                    .iter()
                    .map(|s| self.tuple_(vec![s.clone()]))
                    .collect();
                return self.finite_set(t, true);
            }
            return self.finite_set(vec![self.tuple_(vec![soln])], true);
        }
        let sep = self.separate_poly_nonpoly(system, symbols)?;
        let mut poly_eqs: Vec<Expr> = vec![];
        let mut poly_sol: Vec<Sol> = vec![vec![]];
        if !sep.polys.is_empty() {
            let (ps, pe) = self.handle_poly(&sep.polys, symbols)?;
            poly_sol = ps;
            poly_eqs = pe;
        }
        let mut remaining = poly_eqs;
        remaining.extend(sep.nonpolys.iter().cloned());
        if remaining.is_empty() && sep.denominators.is_empty() && sep.unrad_changed.is_empty() {
            let t: Vec<Expr> = poly_sol
                .iter()
                .map(|s| {
                    self.tuple_(
                        symbols
                            .iter()
                            .map(|x| super::solve::sol_get(s, x))
                            .collect(),
                    )
                })
                .collect();
            return self.finite_set(t, true);
        }
        // Clearing radicals (unrad) adds roots: every solution must satisfy
        // the original equations too.
        let checks = sep
            .unrad_changed
            .iter()
            .map(|e| self.relational(Compound::Equality, e, &self.zero()))
            .collect::<Result<Vec<_>>>()?;
        substitution::solve_system(
            self,
            &remaining,
            symbols,
            poly_sol,
            &[],
            &sep.denominators,
            &checks,
        )
    }
}

fn independent_unknown(ctx: &crate::Context, eq: &Expr, symbols: &[Expr]) -> bool {
    let free = ctx.free_symbols(eq);
    !free.is_empty()
        && symbols.iter().all(|s| !free.contains(s))
        && match eq.node() {
            Node::Compound(Compound::Equality, args) => ctx.is_eq(&args[0], &args[1]).is_none(),
            _ => is_expr(eq) && facts(eq).zero().is_none(),
        }
}

/// When solving generically would lose a parameter fiber, describe the
/// whole solution set by its original equations, not by a candidate list
/// from a coefficient field in which nonzero parameters are invertible.
fn conditional_system(ctx: &crate::Context, system: &[Expr], symbols: &[Expr]) -> Result<Expr> {
    let mut predicates = Vec::new();
    for eq in system {
        // With a strict rational expression every denominator is active.
        // Do not hoist poles from functions with conditional branches.
        let predicate =
            match eq.node() {
                Node::Special(Special::True | Special::False) => eq.clone(),
                Node::Compound(Compound::Equality, args)
                    if args.iter().all(|arg| rational_or_entire(arg, true)) =>
                {
                    eq.clone()
                }
                _ if rational_or_entire(eq, true) => {
                    ctx.relational(Compound::Equality, eq, &ctx.zero())?
                }
                _ => return Err(Error::NotImplemented(
                    "nonlinsolve cannot retain the domain of the independent parameter conditions"
                        .into(),
                )),
            };
        predicates.push(predicate);
        for denominator in ctx.simple_dens(eq, &[]) {
            predicates.push(ctx.relational(Compound::Unequality, &denominator, &ctx.zero())?);
        }
    }
    let domain = ctx.product_set(
        symbols
            .iter()
            .map(|s| match ask(s, Fact::Integer) {
                Some(true) => ctx.set_singleton(Compound::Integers),
                _ if facts(s).real() == Some(true) => ctx.reals(),
                _ => ctx.complexes(),
            })
            .collect(),
    )?;
    ctx.condition_set(
        &ctx.tuple_(symbols.to_vec()),
        &ctx.and_or(true, predicates)?,
        &domain,
    )
}

/// Project a finite univariate rational-polynomial zero set through a total
/// expression. The other symbols in the target remain free parameters.
fn project_polynomial_roots(
    ctx: &crate::Context,
    equation: &Expr,
    target: &Expr,
) -> Result<Option<Expr>> {
    let free = ctx.free_symbols(equation);
    if free.len() != 1 || !rational_or_entire(target, false) {
        return Ok(None);
    }
    let source = free.iter().next().unwrap();
    if !is_symbol(source) || !ctx.free_symbols(target).contains(source) {
        return Ok(None);
    }
    let residual = match equation.node() {
        Node::Compound(Compound::Equality, args) => ctx.sub(&args[0], &args[1])?,
        _ => equation.clone(),
    };
    let gens = std::slice::from_ref(source);
    if !ctx.is_polynomial_in(&residual, source) {
        return Ok(None);
    }
    let Ok(poly) = ctx.poly_new(&residual, gens, None) else {
        return Ok(None);
    };
    if !ctx.poly_all_coeffs(&poly)?.iter().all(|c| {
        matches!(
            c.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    }) {
        return Ok(None);
    }
    let domain = if ask(source, Fact::Integer) == Some(true) {
        ctx.set_singleton(Compound::Integers)
    } else if facts(source).real() == Some(true) {
        ctx.reals()
    } else {
        ctx.complexes()
    };
    let roots = ctx.solveset(equation, source, &domain)?;
    if crate::set_node::set_kind(&roots) == Some(Compound::EmptySet) {
        return Ok(Some(roots));
    }
    if !is_finiteset(&roots) {
        return Ok(None);
    }
    let tuples = ctx
        .elements(&roots)
        .iter()
        .map(|r| Ok(ctx.tuple_(vec![ctx.subs(target, source, r)?])))
        .collect::<Result<Vec<_>>>()?;
    ctx.finite_set(tuples, true).map(Some)
}

// Rational expressions may have explicit poles; the entire targets used
// for projection must be finite at every finite complex input.
fn rational_or_entire(expr: &Expr, rational: bool) -> bool {
    match expr.node() {
        Node::Symbol(_) => {
            ask(expr, Fact::Commutative) != Some(false) && facts(expr).finite() != Some(false)
        }
        Node::Add(args) | Node::Mul(args) => args.iter().all(|e| rational_or_entire(e, rational)),
        Node::Pow([base, exp]) => {
            matches!(exp.as_number(), Some(Number::Integer(n)) if rational || !n.is_negative())
                && rational_or_entire(base, rational)
        }
        Node::Func(Func::Sin | Func::Cos, args) if !rational => {
            args.iter().all(|e| rational_or_entire(e, false))
        }
        _ => matches!(
            expr.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        ),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NonlinsolveContextInternal {
    /// `_separate_poly_nonpoly(system, symbols)`.
    fn separate_poly_nonpoly(&self, system: &[Expr], symbols: &[Expr]) -> Result<Separated>;
    /// `_handle_poly(polys, symbols)`: `(solutions, remaining equations)`.
    fn handle_poly(&self, polys: &[Expr], symbols: &[Expr]) -> Result<(Vec<Sol>, Vec<Expr>)>;
}

impl NonlinsolveContextInternal for crate::Context {
    fn separate_poly_nonpoly(&self, system: &[Expr], symbols: &[Expr]) -> Result<Separated> {
        let mut out = Separated::default();
        for eq in system {
            for d in self.simple_dens(eq, symbols) {
                if !out.denominators.contains(&d) {
                    out.denominators.push(d);
                }
            }
            let mut eq = match eq.node() {
                Node::Compound(Compound::Equality, a) => self.sub(&a[0], &a[1])?,
                _ => eq.clone(),
            };
            let s = self.simplified(&eq)?;
            let without = self.unrad(&s, symbols)?;
            if let Some(u) = without {
                out.unrad_changed.push(eq.clone());
                if u.cov.is_none() {
                    eq = u.eq;
                }
            }
            if crate::build::logic::is_expr(&eq) {
                let num = self.as_numer_denom(&eq).0;
                match self.poly_new(&num, symbols, None) {
                    Ok(_) => out.polys.push(self.expand_(&num)),
                    // Only PolynomialError means "not a polynomial".
                    // Invalid generators and other BasePolynomialErrors must
                    // not silently enter scalar substitution as equations.
                    Err(Error::Polynomial(m)) if bela_polytools::poly::is_polynomial_error(&m) => {
                        out.nonpolys.push(num)
                    }
                    Err(e) => return Err(e),
                }
            } else if eq.is_zero() {
                continue;
            } else {
                out.nonpolys.push(eq);
            }
        }
        Ok(out)
    }
    fn handle_poly(&self, polys: &[Expr], symbols: &[Expr]) -> Result<(Vec<Sol>, Vec<Expr>)> {
        let inexact = polys.iter().any(|p| {
            crate::util::has_where(p, |n| {
                matches!(n.as_number(), Some(crate::number::Number::Float(_)))
            })
        });
        let polys: Vec<Expr> = if inexact {
            let opts = crate::build::simplification_options::NsimplifyOpts {
                rational: Some(true),
                ..Default::default()
            };
            polys
                .iter()
                // Normalize all numeric coefficients before rationalization:
                // mixed Float/radical EX arithmetic can explode during GB
                // reduction (#28664), while inexact RR coefficients must not
                // be used directly for a consistency decision.
                .map(|p| {
                    use crate::build::evalf::{EvalfError, EvalfOptions};
                    let evaluated =
                        self.evalf(p, 15, &EvalfOptions::default())
                            .map_err(|e| match e {
                                EvalfError::PrecisionExhausted(m) => Error::PrecisionExhausted(m),
                                EvalfError::Value(m) => Error::InvalidArgument(m),
                                EvalfError::Type(m) => Error::Type(m),
                                EvalfError::Unsupported(m) => Error::Unsupported(m),
                                EvalfError::NotImplemented(m) => Error::NotImplemented(m),
                            })?;
                    self.nsimplify(&evaluated, &opts)
                })
                .collect::<Result<_>>()?
        } else {
            polys.to_vec()
        };
        let grevlex = self.groebner_basis(&polys, symbols, MonomOrder::Grevlex)?;
        let exprs: Vec<Expr> = grevlex.iter().map(|p| self.poly_as_expr(p)).collect();
        if exprs.iter().any(|e| e.is_one()) {
            return Ok((vec![], vec![]));
        }
        let zero_dim = {
            let n = symbols.len();
            let mut bound = vec![false; n];
            for p in &grevlex {
                let terms = self.poly_terms(p);
                let lm = terms
                    .iter()
                    .map(|(m, _)| m.clone())
                    .max_by(|a, b| {
                        let a32: Vec<u32> = a.iter().map(|&e| e as u32).collect();
                        let b32: Vec<u32> = b.iter().map(|&e| e as u32).collect();
                        MonomOrder::Grevlex.cmp(&a32, &b32)
                    })
                    .unwrap_or_default();
                let nz: Vec<usize> = (0..lm.len()).filter(|&i| lm[i] > 0).collect();
                if nz.len() == 1 {
                    bound[nz[0]] = true;
                }
            }
            bound.iter().all(|b| *b)
        };
        let lex = self.groebner_basis(&polys, symbols, MonomOrder::Lex)?;
        let exact: Vec<Expr> = lex.iter().map(|p| self.poly_as_expr(p)).collect();
        let lex_exprs = if inexact {
            exact
                .iter()
                .map(|p| self.nfloat(p, 15))
                .collect::<Result<_>>()?
        } else {
            exact.clone()
        };
        if zero_dim {
            let mut solved = self.solve_poly_system(&lex_exprs, symbols);
            if inexact && matches!(solved, Err(Error::NotImplemented(_))) {
                // Roots without radicals are isolated from exact coefficients.
                solved = match self.solve_poly_system(&exact, symbols) {
                    Ok(Some(points)) => points
                        .iter()
                        .map(|point| point.iter().map(|v| self.nfloat(v, 15)).collect())
                        .collect::<Result<_>>()
                        .map(Some),
                    other => other,
                };
            }
            match solved {
                Ok(Some(result)) => {
                    let sols = result
                        .into_iter()
                        .map(|r| symbols.iter().cloned().zip(r).collect())
                        .collect();
                    return Ok((sols, vec![]));
                }
                Ok(None) => return Ok((vec![], vec![])),
                // The finitely many solutions are not all expressible: the
                // equations go on to be solved, or stated, one by one.
                Err(Error::NotImplemented(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok((vec![vec![]], lex_exprs))
    }
}
