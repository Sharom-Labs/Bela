//! `PartialDerivative` (`sympy.tensor.toperators`): partial derivatives of
//! tensor expressions by tensors (or symbols).
#[allow(unused_imports)]
use crate::prelude::*;

use super::arrays::{
    Arr, Repl, Val, extract_data as data_of, val_arr, val_contract, val_from, val_permutedims,
};
use super::expr::{get_free_indices, xreplace};
use super::{T, class, is, is_tens_expr, is_tensor, neg, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};

/// The indices of a derivative, as SymPy computes them on construction.
pub struct Contracted {
    pub args: Vec<Expr>,
    pub indices: Vec<Expr>,
    pub free: Vec<(Expr, usize)>,
    pub dum: Vec<(usize, usize)>,
}

/// `{k: -k for k in free}`.
fn flip(t: &Expr) -> Result<Vec<(Expr, Expr)>> {
    Ok(get_free_indices(t)?
        .into_iter()
        .map(|k| {
            let n = neg(&k);
            (k, n)
        })
        .collect())
}

/// `PartialDerivative._contract_indices_for_derivative(expr, variables)`.
pub fn contract_for_derivative(expr: &Expr, variables: &[Expr]) -> Result<Contracted> {
    let mut v = vec![expr.clone()];
    for i in variables {
        if is_tensor(i) {
            v.push(xreplace(i, &flip(i)?)?);
        } else if matches!(i.node(), Node::Symbol(_)) {
            v.push(i.clone());
        }
    }
    let (mut args, indices, free, dum) = super::mul::contract_indices(v, true)?;
    for a in args.iter_mut().skip(1) {
        if is_tensor(a) {
            *a = xreplace(a, &flip(a)?)?;
        }
    }
    Ok(Contracted {
        args,
        indices,
        free,
        dum,
    })
}

/// The indices of the derivative `e`.
pub fn contracted(e: &Expr) -> Result<Contracted> {
    contract_for_derivative(&e.args()[0], &e.args()[1..])
}

/// `PartialDerivative(expr, *variables)` (nested derivatives flattened).
pub fn new(ctx: &Context, expr: &Expr, variables: Vec<Expr>) -> Result<Expr> {
    let (expr, variables) = if is(expr, T::PartialDerivative) {
        let mut v = expr.args()[1..].to_vec();
        v.extend(variables);
        (expr.args()[0].clone(), v)
    } else {
        (expr.clone(), variables)
    };
    let c = contract_for_derivative(&expr, &variables)?;
    Ok(raw(ctx, T::PartialDerivative, c.args))
}

/// `PartialDerivative.doit()`.
pub fn doit(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let c = contracted(e)?;
    new(&ctx, &c.args[0], c.args[1..].to_vec())
}

/// `PartialDerivative._replace_indices(repl)`.
pub fn replace_indices(e: &Expr, repl: &[(Expr, Expr)]) -> Result<Expr> {
    let ctx = e.context();
    let expr = xreplace(&e.args()[0], repl)?;
    let mirrored: Vec<(Expr, Expr)> = repl
        .iter()
        .filter(|(k, v)| super::is_index(k) && super::is_index(v))
        .map(|(k, v)| (neg(k), neg(v)))
        .collect();
    let vars = e.args()[1..]
        .iter()
        .map(|v| xreplace(v, &mirrored))
        .collect::<Result<Vec<_>>>()?;
    new(&ctx, &expr, vars)
}

/// `expr._eval_partial_derivative(s)` of a tensor expression.
pub fn eval_partial(e: &Expr, s: &Expr) -> Result<Expr> {
    match class(e) {
        Some(T::Tensor | T::WildTensor) => super::tensor::eval_partial_derivative(e, s),
        Some(T::TensMul) => super::mul::eval_partial_derivative(e, s),
        Some(T::TensAdd) => super::add::eval_partial_derivative(e, s),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute '_eval_partial_derivative'",
            crate::order::class_name(e)
        ))),
    }
}

/// `PartialDerivative._perform_derivative()`.
pub fn perform_derivative(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut result = e.args()[0].clone();
    for v in &e.args()[1..] {
        result = if is_tens_expr(&result) {
            eval_partial(&result, v)?
        } else if ctx.diff_wrt(v)? {
            ctx.diff1(&result, v)?
        } else {
            ctx.zero()
        };
    }
    Ok(result)
}

/// `expr._expand_partial_derivative()`.
pub fn expand_partial_derivative(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    match class(e) {
        Some(T::PartialDerivative) => {
            let c = contracted(e)?;
            let obj = new(&ctx, &c.args[0], c.args[1..].to_vec())?;
            let expr = obj.args()[0].clone();
            let vars = obj.args()[1..].to_vec();
            if ctx.free_symbols(&c.args[0]).is_empty() {
                return Ok(ctx.zero());
            }
            if is(&expr, T::TensAdd) {
                let args = expr
                    .args()
                    .iter()
                    .map(|a| expand_partial_derivative(&new(&ctx, a, vars.clone())?))
                    .collect::<Result<Vec<_>>>()?;
                return super::add::new(&ctx, args);
            }
            if is(&expr, T::TensMul) {
                if vars.len() == 1 {
                    let mulargs = expr.args().to_vec();
                    let mut terms = vec![];
                    for ind in 0..mulargs.len() {
                        if mulargs[ind].as_number().is_some() {
                            continue;
                        }
                        let d =
                            expand_partial_derivative(&new(&ctx, &mulargs[ind], vars.clone())?)?;
                        let mut v = mulargs[..ind].to_vec();
                        v.push(d);
                        v.extend(mulargs[ind + 1..].iter().cloned());
                        terms.push(super::mul::new(&ctx, v)?);
                    }
                    return super::add::new(&ctx, terms);
                }
                let mut result = expr.clone();
                for v in &vars {
                    result = expand_partial_derivative(&new(&ctx, &result, vec![v.clone()])?)?;
                }
                return Ok(result);
            }
            Ok(obj)
        }
        Some(c) if c.is_expr() => {
            let args = e
                .args()
                .iter()
                .map(|a| {
                    if is_tens_expr(a) {
                        expand_partial_derivative(a)
                    } else {
                        Ok(a.clone())
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            super::rebuild(&ctx, c, args)
        }
        _ => Ok(e.clone()),
    }
}

/// `PartialDerivative._extract_data(replacement_dict)`.
pub fn extract_data(e: &Expr, repl: &Repl) -> Result<(Vec<Expr>, Val)> {
    let ctx = e.context();
    let (mut indices, mut array) = data_of(&e.args()[0], repl)?;
    for variable in &e.args()[1..] {
        if !is_tens_expr(variable) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '_extract_data'",
                crate::order::class_name(variable)
            )));
        }
        let (vi, va) = data_of(variable, repl)?;
        let vi: Vec<Expr> = vi.iter().map(neg).collect();
        let va = val_arr(&va);
        let mut coeffs = vec![];
        let mut vars = vec![];
        for x in &va.data {
            let (c, v) = ctx.as_coeff_mul_expr(x);
            coeffs.push(c);
            vars.push(v);
        }
        let a = match &array {
            Val::Array(a) => a.clone(),
            Val::Scalar(s) => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'shape'",
                    crate::order::class_name(s)
                )));
            }
        };
        let before = a.shape.len();
        // `derive_by_array(array, var_array)`.
        let mut data = vec![];
        for x in &vars {
            for y in &a.data {
                data.push(ctx.diff1(y, x)?);
            }
        }
        let mut shape = vec![vars.len()];
        shape.extend(a.shape.iter());
        let derived = val_from(Arr { shape, data });
        let after = before + 1;
        let inc = after - before;
        let mut p: Vec<usize> = (0..before).map(|i| i + inc).collect();
        p.extend(0..inc);
        let permuted = val_permutedims(&derived, &p)?;
        let mut a = val_arr(&permuted);
        // `array[i, :, ...] /= coeff`
        let first = a.shape[0];
        let stride: usize = a.shape[1..].iter().product();
        for (i, c) in coeffs.iter().enumerate() {
            if i >= first {
                break;
            }
            for k in 0..stride {
                let pos = i * stride + k;
                a.data[pos] = ctx.div(&a.data[pos], c)?;
            }
        }
        array = val_from(a);
        let varindex = vi[0].clone();
        let nv = neg(&varindex);
        if let Some(pos) = indices.iter().position(|x| *x == nv) {
            array = val_contract(&ctx, &array, &[vec![0, pos + 1]])?;
            indices.remove(pos);
        } else {
            indices.push(varindex);
        }
    }
    Ok((indices, array))
}
