//! Batched forward and reverse Jacobians on the shared expression DAG.

use crate::diff::{check_var, dependents, diff_many, local_partials};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;
use crate::{Expr, Node, Result};

/// How to compute a Jacobian.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum JacobianMode {
    /// Reverse mode when there are fewer outputs than inputs, else forward.
    #[default]
    Auto,
    /// One forward pass per input.
    Forward,
    /// One adjoint pass per output.
    Reverse,
}

/// The Jacobian of `outputs` with respect to `inputs` (all symbols), as a
/// row-major `outputs.len() × inputs.len()` vector of rows.
pub fn jacobian(outputs: &[Expr], inputs: &[Expr], mode: JacobianMode) -> Result<Vec<Vec<Expr>>> {
    for x in inputs {
        check_var(x)?;
    }
    let reverse = match mode {
        JacobianMode::Auto => outputs.len() < inputs.len(),
        JacobianMode::Forward => false,
        JacobianMode::Reverse => true,
    };
    if outputs.iter().all(crate::assume::commutes) {
        let fast = if reverse {
            jacobian_reverse(outputs, inputs)
        } else {
            jacobian_forward(outputs, inputs)
        };
        // A local partial the fast rules can't give (a non-real `Abs`
        // argument, a Piecewise, ...): one full derivative per input.
        match fast {
            Err(crate::Error::Unsupported(_)) => {}
            r => return r,
        }
    }
    let mut rows = vec![Vec::with_capacity(inputs.len()); outputs.len()];
    for x in inputs {
        for (row, d) in rows.iter_mut().zip(diff_many(outputs, x)?) {
            row.push(d);
        }
    }
    Ok(rows)
}

/// One tangent pass per input over the shared DAG, the local partial
/// derivatives of each node computed once for all of them.
fn jacobian_forward(outputs: &[Expr], inputs: &[Expr]) -> Result<Vec<Vec<Expr>>> {
    let mut rows = vec![Vec::with_capacity(inputs.len()); outputs.len()];
    let Some(first) = outputs.first().or(inputs.first()) else {
        return Ok(rows);
    };
    let ctx = first.context();
    let order = post_order(outputs);
    let vars: ExprSet = inputs.iter().cloned().collect();
    let dep = dependents(&order, &vars);
    let mut partials: ExprMap<Vec<Option<Expr>>> = ExprMap::default();
    for x in inputs {
        let dx = dependents(&order, &std::iter::once(x.clone()).collect());
        let mut d: ExprMap<Expr> = ExprMap::default();
        for e in order.iter().filter(|e| dx.contains(*e)) {
            let de = if e == x {
                ctx.one()
            } else {
                if let Node::Compound(k, _) = e.node() {
                    return Err(crate::Error::Unsupported(format!(
                        "the fast derivative of {}; use the SymPy-compatible derivative",
                        k.name()
                    )));
                }
                if !partials.contains_key(e) {
                    let p = local_partials(&ctx, e, &|a| dep.contains(a))?;
                    partials.insert(e.clone(), p);
                }
                let mut terms = Vec::new();
                for (a, p) in e.args().iter().zip(&partials[e]) {
                    if let (Some(p), Some(da)) = (p, d.get(a)) {
                        terms.push(if p.is_one() {
                            da.clone()
                        } else {
                            ctx.mul([p.clone(), da.clone()])?
                        });
                    }
                }
                ctx.add(terms)?
            };
            d.insert(e.clone(), de);
        }
        for (row, out) in rows.iter_mut().zip(outputs) {
            row.push(d.get(out).cloned().unwrap_or_else(|| ctx.zero()));
        }
    }
    Ok(rows)
}

fn jacobian_reverse(outputs: &[Expr], inputs: &[Expr]) -> Result<Vec<Vec<Expr>>> {
    let Some(first) = outputs.first().or(inputs.first()) else {
        return Ok(Vec::new());
    };
    let ctx = first.context();
    let order = post_order(outputs);
    let vars: ExprSet = inputs.iter().cloned().collect();
    let dep = dependents(&order, &vars);
    // Local partials are shared between the output passes.
    let mut partials: ExprMap<Vec<Option<Expr>>> = ExprMap::default();
    let mut rows = Vec::with_capacity(outputs.len());
    for out in outputs {
        // Adjoint contributions collected per node, summed when it's reached.
        let mut contrib: ExprMap<Vec<Expr>> = ExprMap::default();
        if dep.contains(out) {
            contrib.insert(out.clone(), vec![ctx.one()]);
        }
        let mut adjoint: ExprMap<Expr> = ExprMap::default();
        for e in order.iter().rev() {
            let Some(parts) = contrib.remove(e) else {
                continue;
            };
            let adj = ctx.add(parts)?;
            if adj.is_zero() {
                continue;
            }
            if !matches!(e.node(), Node::Symbol(_)) {
                if !partials.contains_key(e) {
                    let p = local_partials(&ctx, e, &|a| dep.contains(a))?;
                    partials.insert(e.clone(), p);
                }
                for (a, p) in e.args().iter().zip(&partials[e]) {
                    if let Some(p) = p {
                        let term = if p.is_one() {
                            adj.clone()
                        } else {
                            ctx.mul([adj.clone(), p.clone()])?
                        };
                        contrib.entry(a.clone()).or_default().push(term);
                    }
                }
            }
            adjoint.insert(e.clone(), adj);
        }
        rows.push(
            inputs
                .iter()
                .map(|x| adjoint.get(x).cloned().unwrap_or_else(|| ctx.zero()))
                .collect(),
        );
    }
    Ok(rows)
}

#[cfg(test)]
#[path = "jacobian/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "jacobian/noncommutative_adoption_tests.rs"]
mod noncommutative_adoption_tests;
