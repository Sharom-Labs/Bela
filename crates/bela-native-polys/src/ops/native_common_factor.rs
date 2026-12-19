//! Factor the outer sum only; do not combine the residual denominators.
use crate::op::{Ty, pos};
use crate::{Op, Value};
use num_bigint::BigUint;
use bela_assumptions_checked::native_holes as holes;
use bela_core::ext::simplify_residual::gcd_terms_list;
use bela_core::hash::ExprSet;
use bela_core::traverse::{has_where, try_map_post_order};
use bela_core::{Context, Expr, Node, Number, Result, Special};

pub static FACTOR_OUT_COMMON: Op = Op::function(
    "native.factor_out_common",
    "sympy_bela.Expression.factor_out_common",
    &[pos("e", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let input = a.expr(c, 0)?;
        Ok(Value::Expr(
            c.detached(|| factor_out_common(c.core, input))?,
        ))
    },
);

fn factor_out_common(c: &Context, input: Expr) -> Result<Expr> {
    let (body, guard) =
        holes::branch(&input).map_or((&input, None), |(body, guard)| (body, Some(guard.clone())));
    let Node::Add(terms) = body.node() else {
        return Ok(input);
    };
    if has_where(body, |e| {
        matches!(
            e.node(),
            Node::Number(Number::Float(_))
                | Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
        )
    }) {
        // Distributivity in exact arithmetic does not justify reassociating
        // explicitly inexact or nonfinite coefficients.
        return Ok(input);
    }
    let full = gcd_terms_list(c, terms, false);
    let input_size = occurrences(&input)?;
    let domain = domain_sensitive_parts(body);
    let admit = |candidate: Expr| -> Result<Option<Expr>> {
        if candidate == *body || domain != domain_sensitive_parts(&candidate) {
            return Ok(None);
        }
        let candidate = holes::exclude_poles(c, candidate, vec![], guard.clone())?;
        Ok((occurrences(&candidate)? <= input_size).then_some(candidate))
    };
    if let Some(result) = admit(full.clone())? {
        return Ok(result);
    }
    // Extracting the numeric content as well as the symbolic factor can
    // increase tree size: a*(4/x + 6/y) fits when 2*a*(2/x + 3/y) does not.
    // Put only the exact coefficient back inside the sum and recheck both
    // the domain and budget on that candidate.
    if let Some(symbolic) = absorb_numeric_content(c, &full)?
        && let Some(result) = admit(symbolic)?
    {
        return Ok(result);
    }
    Ok(input)
}

fn absorb_numeric_content(c: &Context, factored: &Expr) -> Result<Option<Expr>> {
    let Node::Mul(factors) = factored.node() else {
        return Ok(None);
    };
    let Some((number, rest)) = factors.split_first() else {
        return Ok(None);
    };
    if !number.as_number().is_some_and(Number::is_exact) || rest.len() < 2 {
        return Ok(None);
    }
    let mut replaced = rest.to_vec();
    for factor in &mut replaced {
        if let Node::Add(terms) = factor.node() {
            let scaled = terms
                .iter()
                .map(|t| c.mul([number.clone(), t.clone()]))
                .collect::<Result<Vec<_>>>()?;
            *factor = c.add(scaled)?;
            return Ok(Some(c.mul(replaced)?));
        }
    }
    Ok(None)
}

/// A conservative domain check: do not remove or introduce an opaque factor
/// or change the bases whose zero sets are excluded by negative powers.
fn domain_sensitive_parts(e: &Expr) -> (ExprSet, ExprSet) {
    let mut stack = vec![e];
    let mut seen = ExprSet::default();
    let mut opaque = ExprSet::default();
    let mut poles = ExprSet::default();
    while let Some(e) = stack.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        match e.node() {
            Node::Add(args) | Node::Mul(args) => stack.extend(args),
            Node::Pow([base, exponent]) if let Some(Number::Integer(n)) = exponent.as_number() => {
                if n.is_negative() {
                    let factors = match base.node() {
                        Node::Mul(args) => args.as_ref(),
                        _ => std::slice::from_ref(base),
                    };
                    poles.extend(
                        factors
                            .iter()
                            .filter(|b| {
                                !b.as_number().is_some_and(|n| n.is_exact() && !n.is_zero())
                            })
                            .cloned(),
                    );
                }
                stack.push(base);
            }
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => (),
            _ => {
                opaque.insert(e.clone());
            }
        }
    }
    (opaque, poles)
}

fn occurrences(e: &Expr) -> Result<BigUint> {
    // Count occurrences in the expression tree, not distinct DAG nodes.
    // Memoization avoids unfolding exponentially shared subexpressions.
    Ok(try_map_post_order(std::slice::from_ref(e), |_, args| {
        Ok(args.into_iter().fold(BigUint::from(1u8), |sum, n| sum + n))
    })?
    .remove(0))
}

crate::register_ops! { FACTOR_OUT_COMMON }
