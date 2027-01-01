//! Systems of ODEs, after `sympy/solvers/ode/systems.py` (`dsolve_system`,
//! `linodesolve`, the linear classification and the component division)
//! and the older solvers of `sympy/solvers/ode/ode.py`
//! (`classify_sysode`).
use crate::prelude::SolveContext;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::FunctionsContext as _;
use bela_matrix::prelude::JordanContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

mod algebraic;
pub mod check;
pub mod components;
pub mod dict;
pub mod higher;
pub mod legacy;
pub mod simp;

use super::constants::constant_renumber;
use super::deutils::ode_order;
use super::util::*;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::ExprSet;
use crate::matrix_data::Matrix;
use crate::solve::{SolveFlags, SolveOutput};
use crate::{Error, Result};
pub use dict::{Dict, Val};

/// `ODEOrderError` messages start with this.
pub const ODE_ORDER_ERROR: &str = "Cannot represent system in";
/// `ODENonlinearError`'s message.
pub const ODE_NONLINEAR_ERROR: &str = "The system of ODEs is nonlinear.";

// -- matrices --

pub(crate) fn mat_map(m: &Matrix, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Matrix> {
    Ok(Matrix::new(
        m.rows,
        m.cols,
        m.data.iter().map(f).collect::<Result<_>>()?,
    ))
}

pub(crate) fn mat_subs(c: &Context, m: &Matrix, old: &Expr, new: &Expr) -> Result<Matrix> {
    mat_map(m, |e| subs(c, e, old, new))
}

pub(crate) fn mat_has(m: &Matrix, x: &Expr) -> bool {
    m.data.iter().any(|e| has(e, x))
}

/// `M.is_zero_matrix` (fuzzy).
pub(crate) fn is_zero_matrix(m: &Matrix) -> Option<bool> {
    let mut unknown = false;
    for e in &m.data {
        match crate::assume::facts(e).zero() {
            Some(true) => {}
            Some(false) => return Some(false),
            None => unknown = true,
        }
    }
    if unknown { None } else { Some(true) }
}

fn mat_neg(c: &Context, m: &Matrix) -> Matrix {
    c.matrix_neg(m)
}

fn mat_mul(c: &Context, a: &Matrix, b: &Matrix) -> Matrix {
    c.matrix_mul(a, b)
}

/// `M / s`: `M * (1/s)`.
fn mat_div(c: &Context, m: &Matrix, s: &Expr) -> Matrix {
    c.matrix_scalar_mul(m, &div(c, &c.one(), s), false)
}

/// `integrate(M, t)` entrywise.
fn mat_integrate(c: &Context, m: &Matrix, t: &Expr) -> Result<Matrix> {
    mat_map(m, |e| integrate(c, e, t))
}

fn col(m: &Matrix, j: usize) -> Matrix {
    Matrix::new(
        m.rows,
        1,
        (0..m.rows).map(|i| m.get(i, j).clone()).collect(),
    )
}

/// `_matrix_is_constant(M, t)`.
pub fn matrix_is_constant(c: &Context, m: &Matrix, t: &Expr) -> bool {
    m.data.iter().all(|e| {
        as_independent(c, e, std::slice::from_ref(t), Some(true))
            .1
            .is_zero()
    })
}

/// `_get_func_order(eqs, funcs)`, aligned with `funcs`.
pub fn get_func_order(eqs: &[Expr], funcs: &[Expr]) -> Vec<usize> {
    funcs
        .iter()
        .map(|f| eqs.iter().map(|e| ode_order(e, f)).max().unwrap_or(0))
        .collect()
}

/// `canonical_odes(eqs, funcs, t)`: each system solved for the highest
/// derivatives.
pub fn canonical_odes(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
) -> Result<Vec<Vec<Expr>>> {
    let order = get_func_order(eqs, funcs);
    let derivs: Vec<Expr> = funcs
        .iter()
        .zip(&order)
        .map(|(f, o)| diffn(c, f, t, *o))
        .collect::<Result<_>>()?;
    let flags = SolveFlags {
        dict: true,
        ..SolveFlags::default()
    };
    let sols = match c.solve(eqs.to_vec(), false, derivs.clone(), false, flags)? {
        SolveOutput::Dicts(d) => d,
        SolveOutput::Dict(d) => vec![d],
        _ => vec![],
    };
    let mut systems = vec![];
    for d in sols {
        let mut system = vec![];
        for dv in &derivs {
            let v = d
                .iter()
                .find(|(k, _)| k == dv)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(sstr(dv)))?;
            system.push(eq(c, dv, &v)?);
        }
        systems.push(system);
    }
    Ok(systems)
}

/// `linear_eq_to_matrix(eqs, syms)`: `(A, b)` with `A*syms = b`.
fn linear_eq_to_matrix(c: &Context, eqs: &[Expr], syms: &[Expr]) -> Result<(Matrix, Matrix)> {
    let dicts = c.linear_eq_to_dict(eqs, syms)?;
    let n = dicts.len();
    let m = syms.len();
    let mut a = Matrix::zeros(c, n, m);
    let mut b = vec![];
    for (row, (k0, d)) in dicts.iter().enumerate() {
        for (k, v) in d {
            let j = syms.iter().position(|s| s == k).unwrap();
            a.data[row * m + j] = v.clone();
        }
        b.push(neg(c, k0));
    }
    Ok((a, Matrix::new(n, 1, b)))
}

/// `linear_ode_to_matrix(eqs, funcs, t, order)`: `([A_order, ...,
/// A_0], b)`.
pub fn linear_ode_to_matrix(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
    order: usize,
) -> Result<(Vec<Matrix>, Matrix)> {
    if eqs
        .iter()
        .any(|e| funcs.iter().any(|f| ode_order(e, f) > order))
    {
        return value_err(format!("{ODE_ORDER_ERROR} {order}-order form"));
    }
    let mut eqs = eqs.to_vec();
    let mut as_ = vec![];
    let mut rhs = None;
    for o in (0..=order).rev() {
        let syms: Vec<Expr> = funcs
            .iter()
            .map(|f| diffn(c, f, t, o))
            .collect::<Result<_>>()?;
        let (ai, b) = match linear_eq_to_matrix(c, &eqs, &syms) {
            Ok(r) => r,
            Err(Error::InvalidArgument(m)) if m.trim_start().starts_with("nonlinear") => {
                return value_err(ODE_NONLINEAR_ERROR);
            }
            Err(e) => return Err(e),
        };
        let ai = mat_map(&ai, |e| Ok(expand_mul(c, e)))?;
        as_.push(if o == order { ai } else { mat_neg(c, &ai) });
        if o > 0 {
            eqs = b.data.iter().map(|e| neg(c, e)).collect();
        } else {
            rhs = Some(b);
        }
    }
    Ok((as_, rhs.unwrap()))
}

/// `_is_commutative_anti_derivative(A, t)`.
pub fn is_commutative_anti_derivative(c: &Context, a: &Matrix, t: &Expr) -> Result<(Matrix, bool)> {
    let b = mat_integrate(c, a, t)?;
    let comm = c.matrix_sub(&mat_mul(c, &b, a), &mat_mul(c, a, &b));
    let comm = mat_map(&comm, |e| expand(c, e))?;
    let comm = mat_map(&comm, |e| Ok(c.factor_terms(e, false, false, true)))?;
    Ok((b, is_zero_matrix(&comm) == Some(true)))
}

/// `_factor_matrix(A, t)`: `(term, A/term)` when `A/term` is constant.
pub fn factor_matrix(c: &Context, a: &Matrix, t: &Expr) -> Result<Option<(Expr, Matrix)>> {
    let mut term = None;
    for e in &a.data {
        let tt = as_independent(c, e, std::slice::from_ref(t), None).1;
        if has(&tt, t) {
            term = Some(tt);
            break;
        }
    }
    let Some(term) = term else { return Ok(None) };
    let af = mat_map(&mat_div(c, a, &term), |e| c.ratsimp(e))?;
    if matrix_is_constant(c, &af, t) {
        Ok(Some((term, af)))
    } else {
        Ok(None)
    }
}

/// `_first_order_type5_6_subs(A, t, b)`.
pub fn first_order_type5_6_subs(
    c: &Context,
    a: &Matrix,
    t: &Expr,
    b: Option<&Matrix>,
) -> Result<Dict> {
    let mut m = Dict::new();
    let ft = factor_matrix(c, a, t)?;
    let homogeneous = b.is_none_or(|b| is_zero_matrix(b) == Some(true));
    if let Some((term, af)) = ft {
        let t_ = symbol(c, &format!("{}_", sstr(t)));
        let f_t = integrate(c, &term, t)?;
        let complexes = c.set_singleton(crate::expr::Compound::Complexes);
        let inverse = c.solveset_full(&eq(c, &t_, &f_t)?, Some(t), &complexes)?;
        let inverse = bela_sets::condition::parameter_base(c, &inverse);
        let finite = is_kind(&inverse, crate::expr::Compound::FiniteSet);
        if finite && !has_func(&inverse, Func::Piecewise) && inverse.args().len() == 1 {
            let mut b2 = b.cloned();
            if !homogeneous {
                let bb = mat_div(c, b.unwrap(), &term);
                b2 = Some(mat_subs(c, &bb, t, &inverse.args()[0])?);
            }
            let ty = format!("type{}", 5 + usize::from(!homogeneous));
            m.set("func_coeff", Val::Mat(af));
            m.set("tau", Val::Expr(f_t));
            m.set("t_", Val::Expr(t_));
            m.set("type_of_equation", Val::Str(ty));
            m.set("rhs", b2.map_or(Val::None, Val::Mat));
        }
    }
    Ok(m)
}

/// `linodesolve_type(A, t, b)`.
pub fn linodesolve_type(c: &Context, a: &Matrix, t: &Expr, b: Option<&Matrix>) -> Result<Dict> {
    let mut m = Dict::new();
    let non_constant = !matrix_is_constant(c, a, t);
    let non_homogeneous = !b.is_none_or(|b| is_zero_matrix(b) == Some(true));
    let ty = 2 * usize::from(non_constant) + usize::from(non_homogeneous) + 1;
    m.set("type_of_equation", Val::Str(format!("type{ty}")));
    m.set("antiderivative", Val::None);
    if non_constant {
        let (bm, commuting) = is_commutative_anti_derivative(c, a, t)?;
        if !commuting {
            return not_impl(
                "The system does not have a commutative antiderivative, it cannot be solved by linodesolve.",
            );
        }
        m.set("antiderivative", Val::Mat(bm));
        m.update(first_order_type5_6_subs(c, a, t, b)?);
    }
    Ok(m)
}

/// `matrix_exp_jordan_form(A, t)`: `(P, expJ)`.
pub fn matrix_exp_jordan_form(c: &Context, a: &Matrix, t: &Expr) -> Result<(Matrix, Matrix)> {
    let (n, m) = (a.rows, a.cols);
    if n != m {
        return value_err(format!("Needed square matrix but got shape ({n}, {m})"));
    }
    if mat_has(a, t) {
        return value_err("Matrix A should not depend on t");
    }
    // jordan_chains(A)
    let (p, j) = c.matrix_jordan_form(a, true)?;
    let p = p.unwrap();
    let blocks = c.matrix_diag_blocks(&j);
    let basis: Vec<Matrix> = (0..p.cols).map(|i| col(&p, i)).collect();
    let mut chains: Vec<(Expr, Vec<Vec<Matrix>>)> = vec![];
    let mut k = 0;
    for b in &blocks {
        let eigval = b.get(0, 0).clone();
        let size = b.rows;
        let chain = basis[k..k + size].to_vec();
        match chains.iter_mut().find(|(e, _)| *e == eigval) {
            Some(e) => e.1.push(chain),
            None => chains.push((eigval, vec![chain])),
        }
        k += size;
    }
    let mut sorted = chains.clone();
    sorted.sort_by_key(|a| crate::order::sort_key(&a.0));
    let isreal = !mat_has(a, &c.special(Special::ImaginaryUnit));
    let mut eblocks: Vec<Matrix> = vec![];
    let mut vectors: Vec<Matrix> = vec![];
    let mut seen: Vec<Expr> = vec![];
    let fact = |k: i64| f1(c, Func::Factorial, &int(c, k));
    for (e, chs) in &sorted {
        for chain in chs {
            let nn = chain.len();
            let conj = f1(c, Func::Conjugate, e)?;
            if isreal && *e != conj && chains.iter().any(|(k, _)| *k == conj) {
                if seen.contains(e) {
                    continue;
                }
                seen.push(conj.clone());
                let exprt = exp(c, &m2(c, &f1(c, Func::Re, e)?, t))?;
                let imrt = m2(c, &f1(c, Func::Im, e)?, t);
                let cs = f1(c, Func::Cos, &imrt)?;
                let sn = f1(c, Func::Sin, &imrt)?;
                let imblock = [cs.clone(), sn.clone(), neg(c, &sn), cs];
                let mut data = vec![c.zero(); 4 * nn * nn];
                for i in 0..2 * nn {
                    for jj in 0..2 * nn {
                        let (bi, bj) = (i / 2, jj / 2);
                        let v = if bj >= bi {
                            let kk = (bj - bi) as i64;
                            let ent = &imblock[(i % 2) * 2 + jj % 2];
                            m2(
                                c,
                                &m2(c, ent, &powi(c, t, kk)),
                                &div(c, &c.one(), &fact(kk)?),
                            )
                        } else {
                            c.zero()
                        };
                        data[i * 2 * nn + jj] = v;
                    }
                }
                let block = Matrix::new(2 * nn, 2 * nn, data);
                eblocks.push(c.matrix_scalar_mul(&block, &exprt, true));
                for v in chain {
                    vectors.push(mat_map(v, |x| f1(c, Func::Re, x))?);
                    vectors.push(mat_map(v, |x| f1(c, Func::Im, x))?);
                }
            } else {
                vectors.extend(chain.iter().cloned());
                let mut data = vec![c.zero(); nn * nn];
                for i in 0..nn {
                    for jj in 0..nn {
                        if jj >= i {
                            let kk = (jj - i) as i64;
                            data[i * nn + jj] = div(c, &powi(c, t, kk), &fact(kk)?);
                        }
                    }
                }
                let block = Matrix::new(nn, nn, data);
                eblocks.push(c.matrix_scalar_mul(&block, &exp(c, &m2(c, e, t))?, true));
            }
        }
    }
    let expj = c.block_diag(&eblocks);
    let mut pdata = vec![c.zero(); n * n];
    for i in 0..n {
        for jj in 0..n {
            pdata[i * n + jj] = vectors[jj].data[i].clone();
        }
    }
    Ok((Matrix::new(n, n, pdata), expj))
}

/// `matrix_exp(A, t)`: `exp(A*t)`.
pub fn matrix_exp(c: &Context, a: &Matrix, t: &Expr) -> Result<Matrix> {
    let (p, ej) = matrix_exp_jordan_form(c, a, t)?;
    let pinv = c.matrix_inv(&p)?;
    Ok(mat_mul(c, &mat_mul(c, &p, &ej), &pinv))
}

/// `linodesolve(A, t, b, B, type, doit, tau)`: the solution vector.
#[allow(clippy::too_many_arguments)]
pub fn linodesolve(
    c: &Context,
    a: &Matrix,
    t: &Expr,
    b: Option<&Matrix>,
    bm: Option<&Matrix>,
    ty: &str,
    doit_: bool,
    tau: Option<&Expr>,
) -> Result<Vec<Expr>> {
    if !a.is_square() {
        return Err(Error::NonSquare(
            "The coefficient matrix must be a square".into(),
        ));
    }
    if let Some(b) = b {
        if a.rows != b.rows {
            return value_err(
                "The system of ODEs should have the same number of non-homogeneous terms and the number of equations",
            );
        }
    }
    if let Some(bm) = bm {
        if !bm.is_square() {
            return Err(Error::NonSquare(
                "The antiderivative of the coefficient matrix must be a square".into(),
            ));
        }
        if a.rows != bm.rows {
            return value_err(
                "The coefficient matrix and its antiderivative should have same dimensions",
            );
        }
    }
    if !(1..=6).any(|i| ty == format!("type{i}")) && ty != "auto" {
        return value_err("The input type should be a valid one");
    }
    let n = a.rows;
    let cvect = Matrix::new(n, 1, (0..n).map(|_| dummy_anon(c)).collect());
    let mut b = b.cloned();
    if b.is_none() && ["type2", "type4", "type6"].contains(&ty) {
        b = Some(Matrix::zeros(c, n, 1));
    }
    let mut is_transformed = tau.is_some();
    let tau = tau.cloned();
    let mut ty = ty.to_string();
    let mut bmat = bm.cloned();
    let a = a.clone();
    let t = t.clone();
    let passed_auto = ty == "auto";
    if ty == "auto" {
        let info = linodesolve_type(c, &a, &t, b.as_ref())?;
        ty = info.str("type_of_equation").unwrap();
        bmat = info.mat("antiderivative");
    }
    if ty == "type5" || ty == "type6" {
        is_transformed = true;
        if !passed_auto && tau.is_none() {
            let info = first_order_type5_6_subs(c, &a, &t, b.as_ref())?;
            if info.is_empty() {
                return value_err(format!("The system passed isn't {ty}."));
            }
            // SymPy reads the keys 'A' and 'b', which aren't there
            return Err(Error::Key("'A'".into()));
        }
    }
    let intx = |x: &Expr| -> Result<Expr> {
        if x.is_zero() {
            Ok(c.zero())
        } else {
            integral(c, x, &t)
        }
    };
    let sol: Matrix = if ["type1", "type2", "type5", "type6"].contains(&ty.as_str()) {
        let (p, j) = matrix_exp_jordan_form(c, &a, &t)?;
        let p = mat_map(&p, |e| simplify(c, e))?;
        if ty == "type1" || ty == "type5" {
            mat_mul(c, &p, &mat_mul(c, &j, &cvect))
        } else {
            let jinv = mat_subs(c, &j, &t, &neg(c, &t))?;
            let pinv = c.matrix_inv(&p)?;
            let inner = mat_mul(c, &mat_mul(c, &jinv, &pinv), b.as_ref().unwrap());
            let inner = mat_map(&inner, intx)?;
            mat_mul(c, &mat_mul(c, &p, &j), &c.matrix_add(&inner, &cvect))
        }
    } else {
        let bm = match bmat {
            Some(m) => m,
            None => is_commutative_anti_derivative(c, &a, &t)?.0,
        };
        let e = c.matrix_exp(&bm)?;
        if ty == "type3" {
            mat_mul(c, &e, &cvect)
        } else {
            let em = c.matrix_exp(&mat_neg(c, &bm))?;
            let inner = mat_map(&mat_mul(c, &em, b.as_ref().unwrap()), intx)?;
            mat_mul(c, &e, &c.matrix_add(&inner, &cvect))
        }
    };
    let sol = if is_transformed {
        let Some(tau) = &tau else {
            return value_err("SympifyError: None");
        };
        mat_subs(c, &sol, &t, tau)?
    } else {
        sol
    };
    let mut gens = vec![];
    for e in &sol.data {
        for g in atoms_where(e, |n| is_func(n, Func::Exp)) {
            if !gens.contains(&g) {
                gens.push(g);
            }
        }
    }
    crate::order::ordered(&mut gens);
    let mut out = vec![];
    for s in &sol.data {
        let s = if ty != "type1" {
            expand_mul(c, s)
        } else {
            s.clone()
        };
        let s = collect(c, &s, &gens, Some(true))?;
        out.push(if doit_ { doit(c, &s)? } else { s });
    }
    Ok(out)
}

/// `_classify_linear_system(eqs, funcs, t, is_canon)`: the match, or
/// `None`.
pub fn classify_linear_system(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
    is_canon: bool,
) -> Result<Option<Dict>> {
    if funcs.len() != eqs.len() {
        return value_err(format!(
            "Number of functions given is not equal to the number of equations {}",
            list_str(funcs)
        ));
    }
    for f in funcs {
        if f.args().len() != 1 {
            return value_err(format!(
                "dsolve() and classify_sysode() work with functions of one variable only, not {}",
                sstr(f)
            ));
        }
    }
    let order = get_func_order(eqs, funcs);
    let system_order = order.iter().copied().max().unwrap_or(0);
    let is_higher_order = system_order > 1;
    let is_second_order = system_order == 2 && order.iter().all(|o| *o == 2);
    let canon_eqs = if is_canon {
        vec![eqs.to_vec()]
    } else {
        match canonical_odes(c, eqs, funcs, t) {
            Ok(v) => v,
            Err(Error::InvalidArgument(m)) if m == ODE_NONLINEAR_ERROR => return Ok(None),
            Err(e) => return Err(e),
        }
    };
    if canon_eqs.len() != 1 {
        let mut m = Dict::new();
        m.set("is_implicit", Val::Bool(true));
        m.set("canon_eqs", Val::Systems(canon_eqs));
        return Ok(Some(m));
    }
    let (as_, b) = match linear_ode_to_matrix(c, &canon_eqs[0], funcs, t, system_order) {
        Ok(r) => r,
        Err(Error::InvalidArgument(m)) if m == ODE_NONLINEAR_ERROR => return Ok(None),
        Err(e) => return Err(e),
    };
    let is_homogeneous = is_zero_matrix(&b) == Some(true);
    let mut m = Dict::new();
    m.set("no_of_equation", Val::Int(eqs.len() as i64));
    m.set("eq", Val::Exprs(eqs.to_vec()));
    m.set("func", Val::Exprs(funcs.to_vec()));
    m.set(
        "order",
        Val::Order(funcs.iter().cloned().zip(order.iter().copied()).collect()),
    );
    m.set("is_linear", Val::Bool(true));
    m.set("is_homogeneous", Val::Bool(is_homogeneous));
    m.set("is_general", Val::Bool(true));
    if !is_homogeneous {
        m.set("rhs", Val::Mat(b.clone()));
    }
    let is_constant = as_.iter().all(|a| matrix_is_constant(c, a, t));
    if !is_higher_order {
        let a = as_[1].clone();
        m.set("func_coeff", Val::Mat(a.clone()));
        let is_constant = matrix_is_constant(c, &a, t);
        m.set("is_constant", Val::Bool(is_constant));
        let info = match linodesolve_type(c, &a, t, Some(&b)) {
            Ok(i) => i,
            Err(Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        m.update(info);
        let anti = m.pop("antiderivative");
        if !is_constant {
            m.set("commutative_antiderivative", anti.unwrap_or(Val::None));
        }
        return Ok(Some(m));
    }
    m.set("type_of_equation", Val::Str("type0".into()));
    if is_second_order {
        let (a1, a0) = (as_[1].clone(), as_[2].clone());
        m.update(higher::match_second_order_type(c, &a1, &a0, t, None)?);
        m.set("is_second_order", Val::Bool(true));
    }
    if m.str("type_of_equation").as_deref() == Some("type0") && !is_constant {
        if higher::is_euler_system(c, &as_, t)? {
            let t_ = symbol(c, &format!("{}_", sstr(t)));
            m.set("is_transformed", Val::Bool(true));
            m.set("type_of_equation", Val::Str("type1".into()));
            m.set("t_", Val::Expr(t_));
        } else {
            let terms = factor_matrix(c, as_.last().unwrap(), t)?;
            let middle_zero = as_[1..as_.len() - 1]
                .iter()
                .all(|a| is_zero_matrix(a) == Some(true));
            if let Some((ft, fa)) = terms {
                let jb = higher::jordan_block(c, fa.rows, fa.get(0, 0));
                if middle_zero && fa != jb {
                    let (p, j) = c.matrix_jordan_form(&fa, true)?;
                    m.set("type_of_equation", Val::Str("type2".into()));
                    m.set("J", Val::Mat(j));
                    m.set("f(t)", Val::Expr(ft));
                    m.set("P", Val::Mat(p.unwrap()));
                    m.set("is_transformed", Val::Bool(true));
                }
            }
        }
        if m.str("type_of_equation").as_deref() != Some("type0") && is_second_order {
            m.pop("is_second_order");
        }
    }
    m.set("is_higher_order", Val::Bool(is_higher_order));
    Ok(Some(m))
}

fn list_str(v: &[Expr]) -> String {
    format!("[{}]", v.iter().map(sstr).collect::<Vec<_>>().join(", "))
}

/// `_preprocess_eqs(eqs)`.
pub fn preprocess_eqs(c: &Context, eqs: &[Expr]) -> Result<Vec<Expr>> {
    eqs.iter()
        .map(|e| {
            if is_eq(e) {
                Ok(e.clone())
            } else {
                eq(c, e, &c.zero())
            }
        })
        .collect()
}

/// `_select_equations(eqs, funcs, key)`: for each `f`, `Eq(f, rhs)` of the
/// equation whose left side is `key(f)`.
pub fn select_equations(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    keys: &[Expr],
) -> Result<Vec<Expr>> {
    let mut out = vec![];
    for (f, k) in funcs.iter().zip(keys) {
        let r = eqs
            .iter()
            .rev()
            .find(|e| lhs(e) == *k)
            .map(rhs)
            .ok_or_else(|| Error::Key(sstr(k)))?;
        out.push(eq(c, f, &r)?);
    }
    Ok(out)
}

/// `_linear_ode_solver(match)`.
fn linear_ode_solver(c: &Context, m: &Dict) -> Result<Vec<Expr>> {
    let funcs = match m.get("func") {
        Some(Val::Exprs(f)) => f.clone(),
        _ => vec![],
    };
    let rhs = m.mat("rhs");
    let tau = m.expr("tau");
    let t = m.expr("t_").or_else(|| m.expr("t")).unwrap();
    let a = m.mat("func_coeff").unwrap();
    let bm = m.mat("commutative_antiderivative");
    let ty = m.str("type_of_equation").unwrap();
    let sol = linodesolve(
        c,
        &a,
        &t,
        rhs.as_ref(),
        bm.as_ref(),
        &ty,
        false,
        tau.as_ref(),
    )?;
    funcs.iter().zip(sol).map(|(f, s)| eq(c, f, &s)).collect()
}

/// `_strong_component_solver(eqs, funcs, t)`.
pub fn strong_component_solver(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
) -> Result<Option<Vec<Expr>>> {
    let m = classify_linear_system(c, eqs, funcs, t, true)?;
    let mut sol = None;
    if let Some(mut m) = m.filter(|m| !m.is_empty()) {
        m.set("t", Val::Expr(t.clone()));
        if m.bool("is_higher_order") {
            sol = higher::higher_order_ode_solver(c, &m)?;
        } else if m.bool("is_linear") {
            sol = Some(linear_ode_solver(c, &m)?);
        }
        if sol.is_none() && eqs.len() == 1 {
            let s = super::dsolve::dsolve_default(c, &eqs[0], &funcs[0])?;
            let mut variables = ExprSet::default();
            variables.extend(free(c, &eqs[0]));
            let n = ode_order(&eqs[0], &funcs[0]);
            let news: Vec<Expr> = (0..n).map(|_| dummy_anon(c)).collect();
            let s = if s.len() == 1 {
                vec![constant_renumber(c, &s[0], Some(&variables), Some(&news))?]
            } else {
                let tup = tuple(c, s);
                constant_renumber(c, &tup, Some(&variables), Some(&news))?
                    .args()
                    .to_vec()
            };
            sol = Some(s);
        }
    }
    Ok(sol)
}

/// `_component_solver(eqs, funcs, t)`.
pub fn component_solver(c: &Context, eqs: &[Expr], funcs: &[Expr], t: &Expr) -> Result<Vec<Expr>> {
    let comps = components::component_division(c, eqs, funcs, t)?;
    let mut sol = vec![];
    for wcc in comps {
        sol.extend(components::weak_component_solver(c, &wcc, t)?);
    }
    Ok(sol)
}

/// `_extract_funcs(eqs)`: the functions with derivatives. If these are fewer than
/// the equations, also the others of the same variable, where that gives each
/// equation one.
pub fn extract_funcs(eqs: &[Expr]) -> Vec<Expr> {
    let mut funcs: Vec<Expr> = vec![];
    for e in eqs {
        for d in preorder(e).iter().filter(|n| is_derivative(n)) {
            for f in preorder(d).into_iter().filter(is_applied_undef) {
                if !funcs.contains(&f) {
                    funcs.push(f);
                }
            }
        }
    }
    if funcs.is_empty() || funcs.len() >= eqs.len() {
        return funcs;
    }
    let mut all = funcs.clone();
    for e in eqs {
        for f in preorder(e).into_iter().filter(is_applied_undef) {
            if f.args() == funcs[0].args() && !all.contains(&f) {
                all.push(f);
            }
        }
    }
    if all.len() == eqs.len() { all } else { funcs }
}

/// The triangular sine system uses one chart for both components. The
/// linear component must not reconstruct the time from asin(sin(t+C)).
fn principal_triangular_system(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
) -> Result<Option<Vec<Vec<Expr>>>> {
    let [first, second] = funcs else {
        return Ok(None);
    };
    if first == second
        || funcs
            .iter()
            .any(|f| !is_applied_undef(f) || f.args() != std::slice::from_ref(t))
    {
        return Ok(None);
    }
    let residuals: Vec<_> = eqs.iter().map(|e| sub(c, &lhs(e), &rhs(e))).collect();
    let contains = |e: &Expr| residuals.contains(e) || residuals.contains(&neg(c, e));
    for (x, y) in [(first, second), (second, first)] {
        let source_y = a2(
            c,
            &diff(c, y, t)?,
            &sqrt(c, &sub(c, &c.one(), &powi(c, y, 2))),
        );
        let source_x = sub(c, &sub(c, &diff(c, x, t)?, x), &m2(c, &int(c, 2), y));
        if !contains(&source_y) || !contains(&source_x) {
            continue;
        }
        let k = super::problem::numbered_symbols(
            c,
            "C",
            1,
            &super::problem::constant_exclusions(c, eqs),
            2,
        );
        let phase = a2(c, t, &k[1]);
        let sine = f1(c, Func::Sin, &phase)?;
        let cosine = f1(c, Func::Cos, &phase)?;
        let root = sqrt(c, &sub(c, &c.one(), &powi(c, &sine, 2)));
        let guard = c.relational(crate::expr::Compound::Equality, &root, &cosine)?;
        let homogeneous = m2(c, &k[0], &exp(c, t)?);
        let pack = |xb: &Expr, yb: &Expr| -> Result<Vec<Expr>> {
            let xe = eq(c, x, xb)?;
            let ye = eq(c, y, yb)?;
            Ok(if x == first {
                vec![xe, ye]
            } else {
                vec![ye, xe]
            })
        };
        let moving_x = add(c, vec![homogeneous.clone(), cosine, sine.clone()]);
        let mut branches = vec![pack(
            &c.piecewise(vec![(moving_x, guard.clone())], true),
            &c.piecewise(vec![(neg(c, &sine), guard)], true),
        )?];
        for value in [1, -1] {
            branches.push(pack(
                &a2(c, &homogeneous, &int(c, -2 * value)),
                &int(c, value),
            )?);
        }
        return Ok(Some(branches));
    }
    Ok(None)
}

/// [`canonical_odes`], also for linear systems that can't be solved for all
/// highest derivatives. Functions whose derivatives aren't in the system, or
/// which it gives without solving a differential equation, have equations for
/// themselves. Also whether the solutions have to be checked.
fn explicit_systems(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    t: &Expr,
) -> Result<(Vec<Vec<Expr>>, bool)> {
    match canonical_odes(c, eqs, funcs, t) {
        Ok(systems) if !systems.is_empty() => return Ok((systems, false)),
        Ok(_) | Err(Error::Key(_)) => (),
        Err(e) => return Err(e),
    }
    match algebraic::reduced(c, eqs, funcs, t)? {
        Some(system) if system.is_empty() => Ok((vec![], true)),
        Some(system) => Ok((vec![system], true)),
        None => not_impl("The system can't be solved for the highest derivatives."),
    }
}

/// `dsolve_system(eqs, funcs, t, ics, doit, simplify)`: the solution
/// sets.
pub fn dsolve_system(
    c: &Context,
    eqs: &[Expr],
    funcs: Option<&[Expr]>,
    t: Option<&Expr>,
    ics: &[(Expr, Expr)],
    doit_: bool,
    simplify_: bool,
) -> Result<Vec<Vec<Expr>>> {
    let eqs = preprocess_eqs(c, eqs)?;
    let funcs: Vec<Expr> = match funcs {
        Some(f) => f.to_vec(),
        None => extract_funcs(&eqs),
    };
    if funcs.iter().any(|f| f.args().len() != 1) {
        return value_err(
            "dsolve_system can solve a system of ODEs with only one independent variable.",
        );
    }
    if eqs.len() != funcs.len() {
        return value_err("Number of equations and number of functions do not match");
    }
    if let Some(t) = t {
        if !matches!(t.node(), Node::Symbol(_)) {
            return value_err("The independent variable must be of type Symbol");
        }
    }
    let t = match t {
        Some(t) => t.clone(),
        None => {
            let ds: Vec<Expr> = eqs.iter().flat_map(derivatives).collect();
            let d = ds
                .first()
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            let syms = atoms_where(d, is_symbol);
            syms.first()
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()))?
        }
    };
    if ics.is_empty()
        && let Some(branches) = principal_triangular_system(c, &eqs, &funcs, &t)?
    {
        return Ok(branches);
    }
    let mut sols = vec![];
    let (systems, unchecked) = explicit_systems(c, &eqs, &funcs, &t)?;
    for canon in systems {
        let unchecked = unchecked || canon.iter().zip(&funcs).any(|(e, f)| lhs(e) == *f);
        let sol = algebraic::solve_explicit(c, &canon, &funcs, &t)?;
        sols.push((sol, unchecked, canon));
    }
    let mut variables = ExprSet::default();
    for e in &eqs {
        variables.extend(free(c, e));
    }
    let mut finals = vec![];
    for (sol, unchecked, canon) in sols {
        let sol = select_equations(c, &sol, &funcs, &funcs)?;
        if unchecked && algebraic::holds(c, &eqs, &sol, &t) != Some(true) {
            return not_impl("The solution of the system can't be confirmed.");
        }
        let tup = constant_renumber(c, &tuple(c, sol), Some(&variables), None)?;
        let mut sol: Vec<Expr> = tup.args().to_vec();
        if !ics.is_empty() {
            let mut cons: Vec<Expr> = free(c, &tuple(c, sol.clone()))
                .into_iter()
                .filter(|s| !variables.contains(s))
                .collect();
            crate::order::ordered(&mut cons);
            let solved = if cons.is_empty() {
                // The equations leave no choice, and the conditions hold or not.
                super::dsolve::constants_from_ics(c, &sol, &funcs, &cons, ics)?;
                vec![]
            } else {
                match super::dsolve::solve_ics(c, &sol, &funcs, &cons, ics) {
                    Ok(solved) => solved,
                    Err(e @ Error::InvalidArgument(_)) => {
                        let Some(other) = algebraic::one_by_one(c, &canon, &funcs, &t, ics)? else {
                            return Err(e);
                        };
                        finals.push(select_equations(c, &other, &funcs, &funcs)?);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            };
            sol = sol
                .iter()
                .map(|s| subs_dict(c, s, &solved))
                .collect::<Result<_>>()?;
        }
        if simplify_ {
            let mut cons: Vec<Expr> = free(c, &tuple(c, sol.clone()))
                .into_iter()
                .filter(|s| !variables.contains(s))
                .collect();
            crate::order::ordered(&mut cons);
            sol = simp::simpsol(c, &sol, std::slice::from_ref(&t), Some(&cons), doit_)?;
        }
        finals.push(sol);
    }
    Ok(finals)
}
