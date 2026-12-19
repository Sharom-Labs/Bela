//! `checksysodesol` (`sympy/solvers/ode/subscheck.py`): checking the
//! solution of a system of ODEs.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::expand::Hints;
use crate::expr::{Context, Expr};
use crate::ode::subscheck::sub_func_doit;
use crate::ode::util::*;
use crate::solve::SolveFlags;
use crate::{Error, Result};

/// `checksysodesol(eqs, sols, func)`: `(passed, [residual per equation])`,
/// `None` for Python's int `0`.
pub fn checksysodesol(
    c: &Context,
    eqs: &[Expr],
    sols: &[Expr],
    func: Option<&[Expr]>,
) -> Result<(bool, Vec<Option<Expr>>)> {
    let eqs: Vec<Expr> = eqs
        .iter()
        .map(|e| {
            if is_eq(e) {
                sub(c, &lhs(e), &rhs(e))
            } else {
                e.clone()
            }
        })
        .collect();
    // Pinned SymPy 1.14 leaves `funcs` unbound when func is supplied. Preserve
    // this public diagnostic rather than silently accepting a corrected call.
    if func.is_some() {
        return Err(Error::UnboundLocal(
            "cannot access local variable 'funcs' where it is not associated with a value".into(),
        ));
    }
    let funcs: Vec<Expr> = match func {
        Some(f) => f.to_vec(),
        None => {
            let mut funcs: Vec<Expr> = vec![];
            for e in &eqs {
                for d in derivatives(e) {
                    for f in applied_undefs(&d) {
                        if !funcs.contains(&f) {
                            funcs.push(f);
                        }
                    }
                }
            }
            funcs
        }
    };
    let one_var = funcs
        .iter()
        .all(|f| is_applied_undef(f) && f.args().len() == 1);
    let mut argsets: Vec<Vec<Expr>> = vec![];
    for f in &funcs {
        let a = f.args().to_vec();
        if !argsets.contains(&a) {
            argsets.push(a);
        }
    }
    if !one_var && argsets.len() != 1 {
        return value_err(format!(
            "func must be a function of one variable, not {}",
            funcs.last().map(sstr).unwrap_or_default()
        ));
    }
    for s in sols {
        if applied_undefs(s).len() != 1 {
            return value_err("solutions should have one function only");
        }
    }
    let mut lhss: Vec<Expr> = vec![];
    for s in sols {
        let l = lhs(s);
        if !lhss.contains(&l) {
            lhss.push(l);
        }
    }
    if funcs.len() != lhss.len() {
        return value_err("number of solutions provided does not match the number of equations");
    }
    let mut dictsol: Vec<(Expr, Expr)> = vec![];
    for s in sols {
        let f = applied_undefs(s)[0].clone();
        let mut s = s.clone();
        if rhs(&s) == f {
            s = eq(c, &rhs(&s), &lhs(&s))?;
        }
        let solved = lhs(&s) == f && !has(&rhs(&s), &f);
        let r = if !solved {
            let r = solve_list(c, &s, &f, SolveFlags::default())?;
            if r.is_empty() {
                return Err(Error::NotImplemented(String::new()));
            }
            r[0].clone()
        } else {
            rhs(&s)
        };
        match dictsol.iter_mut().find(|(k, _)| *k == f) {
            Some(e) => e.1 = r,
            None => dictsol.push((f, r)),
        }
    }
    let mut checkeq = vec![];
    for e in &eqs {
        let mut e = e.clone();
        for f in &funcs {
            let v = dictsol
                .iter()
                .find(|(k, _)| k == f)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(sstr(f)))?;
            e = sub_func_doit(c, &e, f, &v)?;
        }
        if super::super::residual::proves_zero(c, &e) {
            checkeq.push(None);
            continue;
        }
        let ss = simplify(c, &e)?;
        let r = if !ss.is_zero() {
            let h = Hints {
                force: true,
                ..Hints::default()
            };
            let e2 = c.expand_hints(&ss, &h)?;
            Some(if !e2.is_zero() {
                simplify(c, &c.sqrtdenest(&e2, 3)?)?
            } else {
                e2
            })
        } else {
            None
        };
        checkeq.push(r);
    }
    let all_zero = checkeq
        .iter()
        .all(|e| e.as_ref().is_none_or(|e| e.is_zero()));
    Ok((all_zero, checkeq))
}

#[cfg(test)]
mod tests;
