//! Dividing a system of ODEs into its weakly and strongly connected
//! components (`_component_division` of `systems.py`), with SymPy's
//! `connected_components` and `strongly_connected_components`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::strong_component_solver;
use crate::expr::{Context, Expr};
use crate::ode::util::*;
use crate::{Error, Result};

/// `(key, value)` pairs, in order.
type Pairs = Vec<(Expr, Expr)>;
/// Each function and the other functions its equation depends on.
type Dependencies = Vec<(Expr, Vec<Expr>)>;

pub use crate::build::graph::strongly_connected_components;

/// `connected_components((V, E))`.
pub fn connected_components(v: &[Expr], edges: &[(Expr, Expr)]) -> Vec<Vec<Expr>> {
    let mut und = vec![];
    for (a, b) in edges {
        und.push((a.clone(), b.clone()));
        und.push((b.clone(), a.clone()));
    }
    strongly_connected_components(v, &und)
}

/// `_eqs2dict(eqs, funcs)`: each equation's function and the other
/// functions it depends on, and the equations by function.
pub fn eqs2dict(eqs: &[Expr], funcs: &[Expr]) -> Result<(Dependencies, Pairs)> {
    let mut eqsmap = vec![];
    let mut eqsorig = vec![];
    for e in eqs {
        let f1s = applied_undefs(&lhs(e));
        if f1s.len() != 1 {
            return value_err(format!(
                "too many values to unpack (expected 1, got {})",
                f1s.len()
            ));
        }
        let f1 = f1s[0].clone();
        let rhs_funcs = applied_undefs(&rhs(e));
        let f2s: Vec<Expr> = funcs
            .iter()
            .filter(|f| **f != f1 && rhs_funcs.contains(f))
            .cloned()
            .collect();
        match eqsmap
            .iter_mut()
            .find(|(k, _): &&mut (Expr, Vec<Expr>)| *k == f1)
        {
            Some(en) => en.1 = f2s,
            None => eqsmap.push((f1.clone(), f2s)),
        }
        match eqsorig
            .iter_mut()
            .find(|(k, _): &&mut (Expr, Expr)| *k == f1)
        {
            Some(en) => en.1 = e.clone(),
            None => eqsorig.push((f1, e.clone())),
        }
    }
    Ok((eqsmap, eqsorig))
}

/// `_dict2graph(d)`: `(nodes, edges)`.
pub fn dict2graph(d: &[(Expr, Vec<Expr>)]) -> (Vec<Expr>, Vec<(Expr, Expr)>) {
    let nodes = d.iter().map(|(k, _)| k.clone()).collect();
    let mut edges = vec![];
    for (f1, f2s) in d {
        for f2 in f2s {
            edges.push((f1.clone(), f2.clone()));
        }
    }
    (nodes, edges)
}

/// `_component_division(eqs, funcs, t)`: the weakly connected components,
/// each a list of strongly connected ones (lists of equations).
pub fn component_division(
    _c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    _t: &Expr,
) -> Result<Vec<Vec<Vec<Expr>>>> {
    let (eqsmap, eqsorig) = eqs2dict(eqs, funcs)?;
    let (v, e) = dict2graph(&eqsmap);
    let mut out = vec![];
    for cc in connected_components(&v, &e) {
        let sub: Vec<(Expr, Vec<Expr>)> = cc
            .iter()
            .map(|f| eqsmap.iter().find(|(k, _)| k == f).unwrap().clone())
            .collect();
        let (v2, e2) = dict2graph(&sub);
        let sccs = strongly_connected_components(&v2, &e2);
        // `_combine_type1_subsystems` tests `eq.has(list_of_funcs)`, which
        // is never true: the subsystems stay as they are.
        let subsystem: Vec<Vec<Expr>> = sccs
            .iter()
            .map(|scc| {
                scc.iter()
                    .map(|f| eqsorig.iter().find(|(k, _)| k == f).unwrap().1.clone())
                    .collect()
            })
            .collect();
        out.push(subsystem);
    }
    Ok(out)
}

fn funcs_from_canon(eqs: &[Expr]) -> Vec<Expr> {
    eqs.iter().map(|e| lhs(e).args()[0].clone()).collect()
}

/// `_weak_component_solver(wcc, t)`.
pub fn weak_component_solver(c: &Context, wcc: &[Vec<Expr>], t: &Expr) -> Result<Vec<Expr>> {
    let eqs: Vec<Expr> = wcc.iter().flatten().cloned().collect();
    let funcs = funcs_from_canon(&eqs);
    if let Some(sol) = strong_component_solver(c, &eqs, &funcs, t)? {
        if !sol.is_empty() {
            return Ok(sol);
        }
    }
    let mut sol: Vec<Expr> = vec![];
    for scc in wcc {
        let funcs = funcs_from_canon(scc);
        let reps: Vec<(Expr, Expr)> = sol.iter().map(|s| (lhs(s), rhs(s))).collect();
        let comp: Vec<Expr> = scc
            .iter()
            .map(|e| subs_dict(c, e, &reps))
            .collect::<Result<_>>()?;
        match strong_component_solver(c, &comp, &funcs, t)? {
            Some(s) => sol.extend(s),
            None => {
                return Err(Error::NotImplemented(
                    "The system of ODEs passed cannot be solved by dsolve_system.".into(),
                ));
            }
        }
    }
    Ok(sol)
}
