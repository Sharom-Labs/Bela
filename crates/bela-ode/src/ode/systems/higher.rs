//! Higher order linear systems: reduction to first order (with the Euler
//! and `f(t)*J` substitutions) and the second order types, from
//! `systems.py`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::dict::{Dict, Val};
use super::{
    canonical_odes, component_solver, factor_matrix, is_zero_matrix, linear_ode_to_matrix,
    linodesolve, mat_map, matrix_is_constant, select_equations, strong_component_solver,
};
use crate::expr::{Compound, Context, Expr, Node};
use crate::function::FunctionHead;
use crate::matrix_data::Matrix;
use crate::ode::deutils::ode_order;
use crate::ode::problem::function_name;
use crate::ode::util::*;
use crate::{Error, Result};

/// `Matrix.jordan_block(n, value)`.
pub fn jordan_block(c: &Context, n: usize, value: &Expr) -> Matrix {
    let mut m = Matrix::zeros(c, n, n);
    for i in 0..n {
        m.data[i * n + i] = value.clone();
        if i + 1 < n {
            m.data[i * n + i + 1] = c.one();
        }
    }
    m
}

/// `Function(Dummy(name))(arg)`: a function named `name`.
fn named_function(c: &Context, name: &str, arg: &Expr) -> Result<Expr> {
    let h = FunctionHead::undefined(name, &[])?;
    apply(c, &h, std::slice::from_ref(arg))
}

/// `_get_poly_coeffs(poly, order)`: the coefficients, highest first.
fn poly_coeffs(c: &Context, e: &Expr, t: &Expr, order: usize) -> Result<Vec<Expr>> {
    let p = c.poly_new(e, std::slice::from_ref(t), None)?;
    let mut cs = vec![c.zero(); order + 1];
    for (m, v) in c.poly_as_dict(&p) {
        if v.is_zero() {
            continue;
        }
        let k = m[0];
        if k <= order {
            cs[order - k] = v;
        }
    }
    Ok(cs)
}

/// `_is_second_order_type2(A, t)`.
fn is_second_order_type2(c: &Context, a: &Matrix, t: &Expr) -> Result<(bool, Option<Expr>)> {
    let Some((ft, _)) = factor_matrix(c, a, t)? else {
        return Ok((false, None));
    };
    let term = div(c, &c.one(), &ft);
    if !crate::ode::series::is_polynomial_all(c, &term) {
        return Ok((false, Some(term)));
    }
    let p = c.poly_new(&expand(c, &term)?, std::slice::from_ref(t), None)?;
    let lead = c.poly_degree(&p, 0).unwrap_or(0);
    if lead != 2 && lead != 4 {
        return Ok((false, Some(term)));
    }
    let cs = poly_coeffs(c, &expand(c, &term)?, t, 4)?;
    let (a_, b, cc, d, e) = (&cs[0], &cs[1], &cs[2], &cs[3], &cs[4]);
    let a1 = c.powdenest_f(&sqrt(c, a_))?;
    let c1 = c.powdenest_f(&sqrt(c, e))?;
    let b1 = c.powdenest_f(&sqrt(
        c,
        &sub(c, cc, &mul(c, vec![int(c, 2), a1.clone(), c1.clone()])),
    ))?;
    let ok = *b == mul(c, vec![int(c, 2), a1.clone(), b1.clone()])
        && *d == mul(c, vec![int(c, 2), b1.clone(), c1.clone()]);
    let term = add(c, vec![m2(c, &a1, &powi(c, t, 2)), m2(c, &b1, t), c1]);
    Ok((ok, Some(term)))
}

/// `_match_second_order_type(A1, A0, t, b)`.
pub fn match_second_order_type(
    c: &Context,
    a1: &Matrix,
    a0: &Matrix,
    t: &Expr,
    b: Option<&Matrix>,
) -> Result<Dict> {
    let mut m = Dict::new();
    m.set("type_of_equation", Val::Str("type0".into()));
    let n = a1.rows;
    if matrix_is_constant(c, a1, t) && matrix_is_constant(c, a0, t) {
        return Ok(m);
    }
    let s = c.matrix_add(a1, &c.matrix_scalar_mul(a0, t, false));
    let s = mat_map(&s, |e| Ok(expand_mul(c, e)))?;
    if is_zero_matrix(&s) == Some(true) {
        m.set("type_of_equation", Val::Str("type1".into()));
        m.set("A1", Val::Mat(a1.clone()));
    } else if is_zero_matrix(a1) == Some(true) && b.is_none_or(|b| is_zero_matrix(b) == Some(true))
    {
        let (is_type2, term) = is_second_order_type2(c, a0, t)?;
        if is_type2 {
            let term = term.unwrap();
            let cs = poly_coeffs(c, &term, t, 2)?;
            let (a, bb, cc) = (&cs[0], &cs[1], &cs[2]);
            let sq = expand(c, &powi(c, &term, 2))?;
            let am = mat_map(&c.matrix_scalar_mul(a0, &sq, false), |e| c.ratsimp(e))?;
            let k = sub(c, &div(c, &powi(c, bb, 2), &int(c, 4)), &m2(c, a, cc));
            let am = c.matrix_add(&am, &c.matrix_scalar_mul(&Matrix::eye(c, n), &k, true));
            let tau = integrate(c, &div(c, &c.one(), &term), t)?;
            let t_ = symbol(c, &format!("{}_", sstr(t)));
            m.set("type_of_equation", Val::Str("type2".into()));
            m.set("A0", Val::Mat(am));
            m.set("g(t)", Val::Expr(sqrt(c, &term)));
            m.set("tau", Val::Expr(tau));
            m.set("is_transformed", Val::Bool(true));
            m.set("t_", Val::Expr(t_));
        }
    }
    Ok(m)
}

/// `_is_euler_system(As, t)`.
pub fn is_euler_system(c: &Context, as_: &[Matrix], t: &Expr) -> Result<bool> {
    for (i, a) in as_.iter().enumerate() {
        let m = c.matrix_scalar_mul(a, &powi(c, t, i as i64), false);
        let m = mat_map(&m, |e| c.ratsimp(e))?;
        if !matrix_is_constant(c, &m, t) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `_second_order_subs_type1(A, b, funcs, t)`.
fn second_order_subs_type1(
    c: &Context,
    a: &Matrix,
    b: &Matrix,
    funcs: &[Expr],
    t: &Expr,
) -> Result<Vec<Expr>> {
    let u: Vec<Expr> = funcs
        .iter()
        .map(|f| Ok(sub(c, &m2(c, t, &diff(c, f, t)?), f)))
        .collect::<Result<_>>()?;
    let tb = c.matrix_scalar_mul(b, t, true);
    let sol = linodesolve(c, a, t, Some(&tb), None, "auto", false, None)?;
    let reduced: Vec<Expr> = sol
        .iter()
        .zip(&u)
        .map(|(s, uu)| eq(c, uu, s))
        .collect::<Result<_>>()?;
    Ok(canonical_odes(c, &reduced, funcs, t)?.remove(0))
}

/// `_second_order_subs_type2(A, funcs, t_)`.
fn second_order_subs_type2(
    c: &Context,
    a: &Matrix,
    funcs: &[Expr],
    t_: &Expr,
) -> Result<(Vec<Expr>, Vec<Expr>)> {
    let new_funcs: Vec<Expr> = funcs
        .iter()
        .map(|f| named_function(c, &format!("{}_", function_name(f)), t_))
        .collect::<Result<_>>()?;
    let rhss = c.matrix_mul(a, &Matrix::new(new_funcs.len(), 1, new_funcs.clone()));
    let new_eqs = new_funcs
        .iter()
        .zip(&rhss.data)
        .map(|(f, r)| eq(c, &diffn(c, f, t_, 2)?, r))
        .collect::<Result<_>>()?;
    Ok((new_eqs, new_funcs))
}

/// `_second_order_to_first_order(eqs, funcs, t, type, A1, A0, b, t_)`.
#[allow(clippy::too_many_arguments)]
pub fn second_order_to_first_order(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
    ty: &str,
    a1: Option<Matrix>,
    a0: Option<Matrix>,
    b: Option<Matrix>,
    t_: Option<Expr>,
) -> Result<(Vec<Expr>, Vec<Expr>)> {
    let (mut a1, mut a0, mut b) = (a1, a0, b);
    let mut ty = ty.to_string();
    if (ty == "type1" && a1.is_none())
        || (ty == "type2" && a0.is_none())
        || (ty == "auto" && (a1.is_none() || a0.is_none()))
    {
        let (as_, bb) = linear_ode_to_matrix(c, eqs, funcs, t, 2)?;
        if as_[0] != Matrix::eye(c, as_[0].rows) {
            return value_err("The system must be in its canonical form.");
        }
        a1 = Some(as_[1].clone());
        a0 = Some(as_[2].clone());
        b = Some(bb);
    }
    if ty == "auto" {
        let m = match_second_order_type(c, a1.as_ref().unwrap(), a0.as_ref().unwrap(), t, None)?;
        ty = m.str("type_of_equation").unwrap();
        a1 = m.mat("A1");
        a0 = m.mat("A0");
    }
    let mut eqs = eqs.to_vec();
    let mut funcs = funcs.to_vec();
    let mut t = t.clone();
    let mut sys_order = vec![2; funcs.len()];
    if ty == "type1" {
        let b = b.take().unwrap_or_else(|| Matrix::zeros(c, eqs.len(), 1));
        eqs = second_order_subs_type1(c, a1.as_ref().unwrap(), &b, &funcs, &t)?;
        sys_order = vec![1; funcs.len()];
    }
    if ty == "type2" {
        let t2 = t_.unwrap_or_else(|| symbol(c, &format!("{}_", sstr(&t))));
        t = t2.clone();
        let (e, f) = second_order_subs_type2(c, a0.as_ref().unwrap(), &funcs, &t2)?;
        eqs = e;
        funcs = f;
        sys_order = vec![2; funcs.len()];
    }
    higher_order_to_first_order(c, &eqs, &funcs, &sys_order, &t, "type0", &Dict::new())
}

/// `_get_coeffs_from_subs_expression(expr)`.
fn coeffs_from_subs(c: &Context, expr: &Expr) -> Vec<(usize, Expr)> {
    match expr.node() {
        Node::Compound(Compound::Subs, a) => {
            let free_symbol = &a[1].args()[0];
            vec![(ode_order(&a[0], free_symbol), c.one())]
        }
        Node::Mul(_) => {
            let ar = args(expr);
            let order = coeffs_from_subs(c, &ar[1])[0].0;
            vec![(order, ar[0].clone())]
        }
        Node::Add(_) => {
            let mut out: Vec<(usize, Expr)> = vec![];
            for arg in args(expr) {
                let items = if is_mul(&arg) {
                    coeffs_from_subs(c, &arg)
                } else {
                    vec![(coeffs_from_subs(c, &arg)[0].0, c.one())]
                };
                for (k, v) in items {
                    match out.iter_mut().find(|(a, _)| *a == k) {
                        Some(e) => e.1 = v,
                        None => out.push((k, v)),
                    }
                }
            }
            out
        }
        _ => vec![],
    }
}

/// `_higher_order_to_first_order(eqs, sys_order, t, funcs, type, ...)`.
pub fn higher_order_to_first_order(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    sys_order: &[usize],
    t: &Expr,
    ty: &str,
    kw: &Dict,
) -> Result<(Vec<Expr>, Vec<Expr>)> {
    if ty == "type1" {
        let t_ = symbol(c, &format!("{}_", sstr(t)));
        let new_funcs: Vec<Expr> = funcs
            .iter()
            .map(|f| named_function(c, &format!("{}_", function_name(f)), &t_))
            .collect::<Result<_>>()?;
        let max_order = sys_order.iter().copied().max().unwrap_or(0);
        let mut subs_dict: Vec<(Expr, Expr)> = funcs
            .iter()
            .cloned()
            .zip(new_funcs.iter().cloned())
            .collect();
        subs_dict.push((t.clone(), exp(c, &t_)?));
        let dname = match dummy_anon(c).node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => unreachable!(),
        };
        let free_function = FunctionHead::undefined(&dname, &[])?;
        for o in 1..=max_order {
            let ff = apply(c, &free_function, &[log(c, &t_)?])?;
            let expr = m2(c, &diffn(c, &ff, &t_, o)?, &powi(c, &t_, o as i64));
            let coeff_dict = coeffs_from_subs(c, &expr);
            let coeffs: Vec<Expr> = (0..=o)
                .map(|k| {
                    coeff_dict
                        .iter()
                        .find(|(a, _)| *a == k)
                        .map_or_else(|| c.zero(), |(_, v)| v.clone())
                })
                .collect();
            let ft = apply(c, &free_function, std::slice::from_ref(&t_))?;
            let mut sum = c.zero();
            for (i, cf) in coeffs.iter().enumerate() {
                sum = a2(c, &sum, &m2(c, &diffn(c, &ft, &t_, i)?, cf));
            }
            let expr_to_subs = div(c, &sum, &powi(c, t, o as i64));
            for (f, nf) in funcs.iter().zip(&new_funcs) {
                let k = diffn(c, f, t, o)?;
                let v = subs(c, &expr_to_subs, &ft, nf)?;
                match subs_dict.iter_mut().find(|(a, _)| *a == k) {
                    Some(e) => e.1 = v,
                    None => subs_dict.push((k, v)),
                }
            }
        }
        let new_eqs: Vec<Expr> = eqs
            .iter()
            .map(|e| subs_dict_fn(c, e, &subs_dict))
            .collect::<Result<_>>()?;
        let new_eqs = canonical_odes(c, &new_eqs, &new_funcs, &t_)?.remove(0);
        return higher_order_to_first_order(
            c,
            &new_eqs,
            &new_funcs,
            sys_order,
            &t_,
            "type0",
            &Dict::new(),
        );
    }
    if ty == "type2" {
        let max_order = sys_order.iter().copied().max().unwrap_or(0);
        return higher_order_type2_to_sub_systems(
            c,
            kw.mat("J"),
            kw.expr("f_t"),
            funcs,
            t,
            max_order,
            kw.mat("b"),
            kw.mat("P"),
        );
    }
    let mut eqs = eqs.to_vec();
    let mut new_funcs = vec![];
    for (prev, order) in funcs.iter().zip(sys_order) {
        let name = function_name(prev);
        let func = named_function(c, &format!("{name}_0"), t)?;
        new_funcs.push(func.clone());
        let mut sd: Vec<(Expr, Expr)> = vec![(prev.clone(), func)];
        let mut new_eqs = vec![];
        for i in 1..*order {
            let new_func = named_function(c, &format!("{name}_{i}"), t)?;
            sd.push((diffn(c, prev, t, i)?, new_func.clone()));
            new_funcs.push(new_func.clone());
            let prev_f = sd
                .iter()
                .find(|(k, _)| *k == diffn(c, prev, t, i - 1).unwrap())
                .unwrap()
                .1
                .clone();
            new_eqs.push(eq(c, &diff(c, &prev_f, t)?, &new_func)?);
        }
        let mut next = vec![];
        for e in &eqs {
            next.push(subs_dict_fn(c, e, &sd)?);
        }
        next.extend(new_eqs);
        eqs = next;
    }
    Ok((eqs, new_funcs))
}

fn subs_dict_fn(c: &Context, e: &Expr, d: &[(Expr, Expr)]) -> Result<Expr> {
    subs_dict(c, e, d)
}

/// `_higher_order_type2_to_sub_systems(J, f_t, funcs, t, max_order, b, P)`.
#[allow(clippy::too_many_arguments)]
fn higher_order_type2_to_sub_systems(
    c: &Context,
    j: Option<Matrix>,
    f_t: Option<Expr>,
    funcs: &[Expr],
    t: &Expr,
    max_order: usize,
    b: Option<Matrix>,
    p: Option<Matrix>,
) -> Result<(Vec<Expr>, Vec<Expr>)> {
    let (Some(j), Some(f_t)) = (j, f_t) else {
        return value_err(
            "Correctly input for args 'A' and 'f_t' for Linear, Higher Order, Type 2",
        );
    };
    if !matrix_is_constant(c, &j, t) {
        return value_err(
            "Correctly input for args 'A' and 'f_t' for Linear, Higher Order, Type 2",
        );
    }
    let nonzero_b = b.as_ref().is_some_and(|b| is_zero_matrix(b) != Some(true));
    if p.is_none() && nonzero_b {
        return value_err("Provide the keyword 'P' for matrix P in A = P * J * P-1.");
    }
    let new_funcs: Vec<Expr> = funcs
        .iter()
        .map(|f| named_function(c, &format!("{}__0", function_name(f)), t))
        .collect::<Result<_>>()?;
    let nf = Matrix::new(new_funcs.len(), 1, new_funcs.clone());
    let d = mat_map(&nf, |e| diffn(c, e, t, max_order))?;
    let fj = c.matrix_scalar_mul(&j, &f_t, true);
    let mut new_eqs = c.matrix_sub(&d, &c.matrix_mul(&fj, &nf));
    if nonzero_b {
        let pinv = c.matrix_inv(p.as_ref().unwrap())?;
        new_eqs = c.matrix_sub(&new_eqs, &c.matrix_mul(&pinv, b.as_ref().unwrap()));
    }
    let eqs = canonical_odes(c, &new_eqs.data, &new_funcs, t)?.remove(0);
    Ok((eqs, new_funcs))
}

/// `_higher_order_ode_solver(match)`.
pub fn higher_order_ode_solver(c: &Context, m: &Dict) -> Result<Option<Vec<Expr>>> {
    let eqs = match m.get("eq") {
        Some(Val::Exprs(e)) => e.clone(),
        _ => vec![],
    };
    let funcs = match m.get("func") {
        Some(Val::Exprs(f)) => f.clone(),
        _ => vec![],
    };
    let mut t = m.expr("t").unwrap();
    let sysorder: Vec<usize> = match m.get("order") {
        Some(Val::Order(o)) => o.iter().map(|(_, k)| *k).collect(),
        _ => vec![],
    };
    let ty = m.str("type_of_equation").unwrap_or_else(|| "type0".into());
    let is_second_order = m.bool("is_second_order");
    let is_transformed = m.bool("is_transformed");
    let is_euler = is_transformed && ty == "type1";
    let is_higher_order_type2 = is_transformed && ty == "type2" && m.has("P");
    let (new_eqs, new_funcs) = if is_second_order {
        second_order_to_first_order(
            c,
            &eqs,
            &funcs,
            &t,
            &ty,
            m.mat("A1"),
            m.mat("A0"),
            m.mat("rhs"),
            m.expr("t_"),
        )?
    } else {
        let mut kw = Dict::new();
        if let Some(v) = m.get("J") {
            kw.set("J", v.clone());
        }
        if let Some(v) = m.get("f(t)") {
            kw.set("f_t", v.clone());
        }
        if let Some(v) = m.get("P") {
            kw.set("P", v.clone());
        }
        if let Some(v) = m.get("rhs") {
            kw.set("b", v.clone());
        }
        higher_order_to_first_order(c, &eqs, &funcs, &sysorder, &t, &ty, &kw)?
    };
    if is_transformed {
        if let Some(t_) = m.expr("t_") {
            t = t_;
        }
    }
    let new_eqs = if !is_higher_order_type2 {
        let keys: Vec<Expr> = new_funcs
            .iter()
            .map(|f| diff(c, f, &t))
            .collect::<Result<_>>()?;
        select_equations(c, &new_eqs, &keys, &keys)?
    } else {
        new_eqs
    };
    let mut sol = None;
    if !is_higher_order_type2 {
        match strong_component_solver(c, &new_eqs, &new_funcs, &t) {
            Ok(s) => sol = s,
            Err(Error::NotImplemented(_)) => sol = None,
            Err(e) => return Err(e),
        }
    }
    if sol.is_none() {
        match component_solver(c, &new_eqs, &new_funcs, &t) {
            Ok(s) => sol = Some(s),
            Err(Error::NotImplemented(_)) => sol = None,
            Err(e) => return Err(e),
        }
    }
    let Some(sol) = sol else { return Ok(None) };
    let is_second_order_type2 = is_second_order && ty == "type2";
    let underscores = if is_transformed { "__" } else { "_" };
    let keys: Vec<Expr> = funcs
        .iter()
        .map(|f| named_function(c, &format!("{}{underscores}0", function_name(f)), &t))
        .collect::<Result<_>>()?;
    let mut sol = select_equations(c, &sol, &funcs, &keys)?;
    if is_transformed {
        if is_second_order_type2 {
            let g_t = m.expr("g(t)").unwrap();
            let tau = m.expr("tau").unwrap();
            sol = sol
                .iter()
                .map(|s| eq(c, &lhs(s), &m2(c, &subs(c, &rhs(s), &t, &tau)?, &g_t)))
                .collect::<Result<_>>()?;
        } else if is_euler {
            let t0 = m.expr("t").unwrap();
            let tau = m.expr("t_").unwrap();
            sol = sol
                .iter()
                .map(|s| subs(c, s, &tau, &log(c, &t0)?))
                .collect::<Result<_>>()?;
        } else if is_higher_order_type2 {
            let p = m.mat("P").unwrap();
            let v = Matrix::new(sol.len(), 1, sol.iter().map(rhs).collect());
            let sv = c.matrix_mul(&p, &v);
            sol = funcs
                .iter()
                .zip(&sv.data)
                .map(|(f, s)| eq(c, f, s))
                .collect::<Result<_>>()?;
        }
    }
    Ok(Some(sol))
}
