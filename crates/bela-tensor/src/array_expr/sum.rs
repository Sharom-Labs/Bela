//! Shape-preserving array sums. Limit parsing and binding use the same
//! native machinery as Sum; finite array arithmetic stays in the engine.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{add, elements, product, shape::get_shape, value_error};
use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::number::Number;
use num_bigint::BigInt;
use bela_matrices::expressions as mx;

fn integer(e: &Expr) -> Option<BigInt> {
    match e.node() {
        Node::Number(Number::Integer(n)) => Some(n.to_big()),
        _ => None,
    }
}

/// Materialize finite summands in the same Cartesian order as master.
/// Only literal integer limits are expandable, including wide integers.
pub fn finite_terms(e: &Expr, deep: bool) -> Result<Option<Vec<Expr>>> {
    let ctx = e.context();
    let f = if deep {
        ctx.doit(&e.args()[0])?
    } else {
        e.args()[0].clone()
    };
    if e.args()[1..]
        .iter()
        .any(|l| l.args()[1..].iter().any(|b| integer(b).is_none()))
    {
        return Ok(None);
    }
    if e.args()[1..]
        .iter()
        .any(|l| integer(&l.args()[1]).unwrap() > integer(&l.args()[2]).unwrap())
    {
        return Ok(Some(Vec::new()));
    }
    let mut pending = vec![(f, e.args()[1..].iter().rev().cloned().collect::<Vec<_>>())];
    let mut terms = Vec::new();
    while let Some((f, mut limits)) = pending.pop() {
        let Some(limit) = limits.pop() else {
            terms.push(f);
            continue;
        };
        let a = limit.args();
        let lo = integer(&a[1]).expect("literal bounds checked");
        let mut i = integer(&a[2]).expect("literal bounds checked");
        // Ordinary empty array sums, not scalar Sum's Karr reversal.
        while i >= lo {
            let value = ctx.integer(i.clone());
            i -= 1;
            let body = ctx.subs(&f, &a[0], &value)?;
            let remaining = limits
                .iter()
                .map(|l| {
                    let args = l.args();
                    // A bound variable declaration is not a free occurrence.
                    ctx.tuple(&[
                        args[0].clone(),
                        ctx.subs(&args[1], &a[0], &value)?,
                        ctx.subs(&args[2], &a[0], &value)?,
                    ])
                })
                .collect::<Result<Vec<_>>>()?;
            pending.push((body, remaining));
        }
    }
    Ok(Some(terms))
}

/// The explicit-expansion plan. Keeping an ArrayAdd wrapper even for a
/// single matrix lets the binding normalize its literal representation.
pub fn explicit_body(e: &Expr) -> Result<Expr> {
    if e.args()[1..]
        .iter()
        .any(|l| l.args()[1..].iter().any(|b| integer(b).is_none()))
    {
        return Err(value_error(
            "cannot express explicit form of array sum with symbolic limits",
        ));
    }
    let shape = required_shape(e)?;
    if shape.iter().any(|s| integer(s).is_none()) {
        return Err(value_error(
            "cannot express explicit array with symbolic shape",
        ));
    }
    let terms = finite_terms(e, false)?.expect("literal bounds checked");
    if terms.is_empty() {
        elements::zero_array(&e.context(), shape)
    } else {
        add::new(&e.context(), terms, false)
    }
}

/// Evaluate finite sums, or factor an index-independent symbolic sum.
/// Unresolved dependent sums keep their native binder and shape.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    let ctx = e.context();
    if let Some(terms) = finite_terms(e, deep)? {
        return if terms.is_empty() {
            elements::zero_array(&ctx, required_shape(e)?)
        } else if terms.iter().all(super::is_matrix_expr) {
            mx::matadd::new_evaluated(&ctx, terms)
        } else {
            add::array_add(&ctx, terms)
        };
    }
    let f = if deep {
        ctx.doit(&e.args()[0])?
    } else {
        e.args()[0].clone()
    };
    let variables: Vec<_> = e.args()[1..].iter().map(|l| &l.args()[0]).collect();
    // Dependent bounds require nested summation rather than multiplying
    // interval lengths. In particular, triangular domains must not become
    // an expression containing a leaked bound variable.
    let rectangular = e.args()[1..].iter().all(|l| {
        l.args()[1..].iter().all(|b| {
            let free = ctx.free_symbols(b);
            variables.iter().all(|v| !free.contains(*v))
        })
    });
    if rectangular {
        // ArraySum's concrete ranges are empty, not Karr-reversed. Scalar
        // Sum may be reused only on a domain where those conventions agree.
        let mut valid = true;
        for l in &e.args()[1..] {
            let a = l.args();
            let length = ctx.add([ctx.sub(&a[2], &a[1])?, ctx.one()])?;
            if super::rel_true(Compound::StrictLessThan, &a[2], &a[1]) {
                return elements::zero_array(&ctx, required_shape(e)?);
            }
            valid &= crate::assume::facts(&length).nonnegative() == Some(true)
                && a[1..].iter().all(|b| {
                    let facts = crate::assume::facts(b);
                    facts.finite() == Some(true) && facts.integer() == Some(true)
                });
        }
        if valid {
            let (coefficient, arrays) = super::coefficients::term(&f)?;
            let constant_arrays = arrays.iter().all(|a| {
                let free = ctx.free_symbols(a);
                variables.iter().all(|v| !free.contains(*v))
            });
            if constant_arrays {
                let scalar = ctx.limits_new(Compound::Sum, &coefficient, &e.args()[1..], 1)?;
                let weight = ctx.limits_doit(&scalar, false)?;
                if weight != scalar {
                    if weight.is_zero() && !arrays.is_empty() {
                        return elements::zero_array(&ctx, required_shape(e)?);
                    }
                    return super::coefficients::rebuild(&ctx, weight, arrays);
                }
            }
        }
    }
    ctx.limits_new(crate::array_expr::sum_head(), &f, &e.args()[1..], 1)
}

fn required_shape(e: &Expr) -> Result<Vec<Expr>> {
    get_shape(e)?.ok_or_else(|| value_error("array sum has no shape"))
}

/// Pull scoped sums through a tensor product, alpha-renaming before a
/// binder crosses another operand. Only enclosing limit variables are in
/// scope in a limit's bounds; its own declaration does not bind them.
pub(super) fn lift_tensor_product(ctx: &crate::Context, args: &[Expr]) -> Result<Option<Expr>> {
    use super::{ArrClass as A, is};
    if !args.iter().any(|arg| is(arg, A::ArraySum)) {
        return Ok(None);
    }
    let mut factors = Vec::new();
    let mut limits = Vec::new();
    for arg in args {
        if !is(arg, A::ArraySum) {
            factors.push(arg.clone());
            continue;
        }
        let old = &arg.args()[1..];
        let fresh = old
            .iter()
            .map(|l| ctx.dummy(Some(&l.args()[0].to_string()), &[], None))
            .collect::<Result<Vec<_>>>()?;
        let mut body = arg.args()[0].clone();
        for (l, d) in old.iter().zip(&fresh) {
            body = ctx.subs(&body, &l.args()[0], d)?;
        }
        for (i, l) in old.iter().enumerate() {
            let mut lo = l.args()[1].clone();
            let mut hi = l.args()[2].clone();
            for (outer, d) in old[i + 1..].iter().zip(&fresh[i + 1..]) {
                lo = ctx.subs(&lo, &outer.args()[0], d)?;
                hi = ctx.subs(&hi, &outer.args()[0], d)?;
            }
            limits.push(ctx.tuple(&[fresh[i].clone(), lo, hi])?);
        }
        factors.push(body);
    }
    let body = product::tensor_product(ctx, factors)?;
    ctx.limits_new(crate::array_expr::sum_head(), &body, &limits, 1)
        .map(Some)
}

#[cfg(test)]
#[path = "sum/tests.rs"]
mod tests;
