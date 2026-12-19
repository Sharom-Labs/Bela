//! `sympy/solvers/deutils.py`: the order of a differential equation and
//! the preprocessing shared by `dsolve` and `pdsolve`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::Result;
use crate::assume::facts;
use crate::expr::{Context, Expr, Node};

/// `ode_order(expr, func)`: the order of the highest derivative of `func`
/// in `expr`.
pub fn ode_order(expr: &Expr, func: &Expr) -> usize {
    if !has(expr, func) {
        return 0;
    }
    if is_derivative(expr) {
        let n = variables(expr).len();
        let inner = &expr.args()[0];
        if inner == func {
            return n;
        }
        let a = inner.args();
        return n + a.iter().map(|x| ode_order(x, func)).max().unwrap_or(0);
    }
    expr.args()
        .iter()
        .map(|x| ode_order(x, func))
        .max()
        .unwrap_or(0)
}

/// `_preprocess(expr, func, hint='_Integral')`: evaluate the derivatives
/// that involve `func` (or its variables), finding `func` when it isn't
/// given.
pub fn preprocess(c: &Context, expr: &Expr, func: Option<&Expr>) -> Result<(Expr, Expr)> {
    let mut expr = expr.clone();
    if let Node::Pow([b, e]) = expr.node() {
        if facts(e).positive() == Some(true) {
            expr = b.clone();
        }
    }
    let mut derivs = derivatives(&expr);
    crate::order::ordered(&mut derivs);
    let func = match func {
        Some(f) => f.clone(),
        None => {
            let mut funcs: Vec<Expr> = vec![];
            for d in &derivs {
                for f in applied_undefs(d) {
                    if !funcs.contains(&f) {
                        funcs.push(f);
                    }
                }
            }
            if funcs.len() != 1 {
                return value_err(format!(
                    "The function cannot be automatically detected for {}.",
                    sstr(&expr)
                ));
            }
            funcs.pop().unwrap()
        }
    };
    let fvars = func.args().to_vec();
    let mut reps = vec![];
    for d in &derivs {
        if has(d, &func) || variables(d).iter().any(|v| fvars.contains(v)) {
            reps.push((d.clone(), doit(c, d)?));
        }
    }
    let eq = subs_seq(c, &expr, &reps)?;
    Ok((eq, func))
}
