//! Domain-preserving cancellation of exact rational expressions.

use crate::options::PolyOpts;
use crate::prelude::*;
use bela_core::assume::{Fact, ask, is_number_deep};
use bela_core::number::Number;
use bela_core::{Context, Expr, Node, Result};

/// Return the reduced expression and the polynomial bases whose zeros it
/// no longer excludes. Only inspect the strict rational grammar: pulling a
/// denominator out of a conditional or an arbitrary function is unsound.
/// Outside that grammar, decline the transformation and keep the input.
pub fn cancel(c: &Context, input: &Expr) -> Result<(Expr, Vec<Expr>)> {
    c.check_owned(input)?;
    let Some(old) = poles(c, input, None) else {
        return Ok((input.clone(), vec![]));
    };
    let reduced = c.cancel_opts(input, &PolyOpts::default())?;
    let lost = if &reduced == input {
        vec![]
    } else {
        lost(c, old, &reduced, &PolyOpts::default())?
    };
    Ok((reduced, lost))
}

/// `None` means the source's domain could not be represented as the
/// complement of polynomial poles. A transform must not discard it.
pub fn lost_poles(c: &Context, input: &Expr, output: &Expr) -> Result<Option<Vec<Expr>>> {
    lost_poles_with_options(c, input, output, None)
}

/// Compare rational-expression poles in the requested algebraic coefficient
/// field. A coefficient is a fixed finite number, never another variable or
/// a subexpression whose domain might change under substitution.
pub fn lost_poles_with_options(
    c: &Context,
    input: &Expr,
    output: &Expr,
    opts: Option<&PolyOpts>,
) -> Result<Option<Vec<Expr>>> {
    c.check_all([input, output])?;
    if input == output {
        return Ok(Some(vec![]));
    }
    let opts = opts.cloned().unwrap_or_default();
    poles(c, input, opts.domain.as_ref())
        .map(|old| lost(c, old, output, &opts))
        .transpose()
}

fn lost(c: &Context, old: Vec<Expr>, output: &Expr, opts: &PolyOpts) -> Result<Vec<Expr>> {
    if old.is_empty() {
        return Ok(old);
    }
    let Some(new) = poles(c, output, opts.domain.as_ref()) else {
        // For example factoring into algebraic coefficients: don't guess
        // which poles are redundant in a domain we cannot compare.
        return Ok(old);
    };
    let mut lost = Vec::new();
    for base in old {
        if new.contains(&base) {
            continue;
        }
        if new.is_empty() {
            lost.push(base);
            continue;
        }
        let inputs: Vec<_> = std::iter::once(base.clone())
            .chain(new.iter().cloned())
            .collect();
        let Ok(poly) = c.parallel_poly_from_expr_opts(&inputs, opts)? else {
            lost.push(base);
            continue;
        };
        // Ignore multiplicity: x is still a pole if only one copy of x in
        // the denominator survived. The square-free part removes each
        // surviving irreducible factor at most once.
        let mut missing = c.poly_sqf_part(&poly[0])?;
        for retained in &poly[1..] {
            let shared = c.poly_gcd2(&missing, retained)?;
            missing = c.poly_exquo(&missing, &shared)?;
        }
        let missing = c.poly_as_expr(&missing);
        if !missing.is_number() {
            lost.push(missing);
        }
    }
    Ok(lost)
}

fn poles(c: &Context, expr: &Expr, domain: Option<&bela_polys::domain::Dom>) -> Option<Vec<Expr>> {
    use bela_polys::domain::Dom;
    let coefficient = |e: &Expr| {
        domain.is_some_and(|d| {
            matches!(d, Dom::Alg(_) | Dom::QQ_I | Dom::ZZ_I)
                && is_number_deep(e)
                && ask(e, Fact::Algebraic) == Some(true)
                && ask(e, Fact::Finite) == Some(true)
                && c.domain_from_sympy(e, d).is_ok()
        })
    };
    let mut work = vec![expr];
    let mut poles = Vec::new();
    while let Some(node) = work.pop() {
        match node.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => (),
            Node::Symbol(_) if bela_core::assume::commutes(node) => (),
            _ if coefficient(node) => (),
            Node::Add(args) | Node::Mul(args) => work.extend(args),
            Node::Pow([base, exponent]) => {
                let Some(Number::Integer(n)) = exponent.as_number() else {
                    return None;
                };
                if n.is_negative() {
                    // At points where base itself is defined, it vanishes
                    // exactly where its numerator does.
                    let (numerator, _) = c.as_numer_denom(base);
                    if numerator.is_zero() {
                        return None;
                    }
                    for factor in c.make_mul_args(&numerator) {
                        if !factor.is_number() && !poles.contains(&factor) {
                            poles.push(factor);
                        }
                    }
                }
                work.push(base);
            }
            _ => return None,
        }
    }
    Some(poles)
}
