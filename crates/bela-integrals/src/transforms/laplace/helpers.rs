//! `laplace_correspondence` and `laplace_initial_conds`: the helpers for
//! solving differential equations by Laplace transform.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::expr::{Context, Expr, Func};
use crate::function::FunctionHead;
use bela_solvers::ode_helpers as u;

/// `laplace_correspondence(f, fdict)`, `fdict` as `(y, Y)` pairs.
pub fn laplace_correspondence(
    c: &Context,
    f: &Expr,
    fdict: &[(FunctionHead, FunctionHead)],
) -> Result<Expr> {
    c.check(f)?;
    correspondence(c, f, fdict)
}

fn correspondence(c: &Context, f: &Expr, fdict: &[(FunctionHead, FunctionHead)]) -> Result<Expr> {
    if !crate::build::matching::is_expr(f)
        || (!u::has_func(f, Func::LaplaceTransform)
            && !u::has_func(f, Func::InverseLaplaceTransform))
    {
        return Ok(f.clone());
    }
    let p = u::wild(c, "p", &[])?;
    let s = u::wild(c, "s", &[])?;
    let t = u::wild(c, "t", &[])?;
    let a = u::wild(c, "a", &[])?;
    for (y, big_y) in fdict {
        let pat = c.func_unevaluated(
            Func::LaplaceTransform,
            &[c.apply(y, std::slice::from_ref(&a))?, t.clone(), s.clone()],
        )?;
        if let Some(m) = u::mtch(c, f, &pat)?
            && u::get(&m, &a) == u::get(&m, &t)
        {
            return c.apply(big_y, &[u::get(&m, &s).expect("matched")]);
        }
        let pat = c.func_unevaluated(
            Func::InverseLaplaceTransform,
            &[
                c.apply(big_y, std::slice::from_ref(&a))?,
                s.clone(),
                t.clone(),
                p.clone(),
            ],
        )?;
        if let Some(m) = u::mtch(c, f, &pat)?
            && u::get(&m, &a) == u::get(&m, &s)
        {
            return c.apply(y, &[u::get(&m, &t).expect("matched")]);
        }
    }
    let args = u::args(f)
        .iter()
        .map(|x| correspondence(c, x, fdict))
        .collect::<Result<Vec<_>>>()?;
    c.rebuild(f.node(), args)
}

/// `laplace_initial_conds(f, t, fdict)`, `fdict` as `(y, [y(0), y'(0),
/// ...])` pairs.
pub fn laplace_initial_conds(
    c: &Context,
    f: &Expr,
    t: &Expr,
    fdict: &[(FunctionHead, Vec<Expr>)],
) -> Result<Expr> {
    c.check(f)?;
    let mut f = f.clone();
    for (y, ic) in fdict {
        let yt = c.apply(y, std::slice::from_ref(t))?;
        for (k, v) in ic.iter().enumerate() {
            let query = if k == 0 {
                c.apply(y, &[c.zero()])?
            } else {
                let d = c.derivative_(&yt, vec![(t.clone(), c.int(k as i64))], false)?;
                u::subs_obj(c, &d, t, &c.zero())?
            };
            f = c.replace_pattern(&f, &query, v, None, false)?.0;
        }
    }
    Ok(f)
}
