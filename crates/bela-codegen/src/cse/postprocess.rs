//! The `postprocess` idioms of `cse_main.py`: `reps_toposort`,
//! `cse_separate` and `cse_release_variables`.

use super::Replacements;
use bela_core::Error;
use bela_core::display::to_str;
use bela_core::hash::ExprSet;
use bela_core::{Compound, Context, Expr, Node, Result};

/// SymPy's `topological_sort((range(n), edges))` with the default key:
/// among the vertices that are ready, the smallest comes first.
fn topological_sort(n: usize, edges: &[(usize, usize)]) -> Result<Vec<usize>> {
    let mut e: Vec<(usize, usize)> = edges.to_vec();
    let mut s: Vec<usize> = (0..n)
        .filter(|v| !e.iter().any(|&(_, w)| w == *v))
        .collect();
    s.sort_unstable_by(|a, b| b.cmp(a));
    let mut l = Vec::with_capacity(n);
    while let Some(node) = s.pop() {
        l.push(node);
        for (u, v) in e.clone() {
            if u != node {
                continue;
            }
            let pos = e.iter().position(|&x| x == (u, v)).expect("present");
            e.remove(pos);
            if e.iter().any(|&(_, w)| w == v) {
                continue;
            }
            match s.iter().position(|&x| v > x) {
                Some(i) => s.insert(i, v),
                None => s.push(v),
            }
        }
    }
    if !e.is_empty() {
        return Err(Error::InvalidArgument("cycle detected".into()));
    }
    Ok(l)
}

/// `reps_toposort(r)`: `(k1, v1)` before `(k2, v2)` when `k1` is a free
/// symbol of `v2`.
pub fn reps_toposort(ctx: &Context, r: &[(Expr, Expr)]) -> Result<Vec<(Expr, Expr)>> {
    let free: Vec<ExprSet> = r.iter().map(|(_, v)| ctx.free_symbols(v)).collect();
    let mut edges = Vec::new();
    for (c1, (k1, _)) in r.iter().enumerate() {
        for (c2, fs) in free.iter().enumerate() {
            if fs.contains(k1) {
                edges.push((c1, c2));
            }
        }
    }
    Ok(topological_sort(r.len(), &edges)?
        .into_iter()
        .map(|i| r[i].clone())
        .collect())
}

/// `cse_separate(r, e)`: the equations `Eq(symbol, expr)` of `e` move to
/// the replacements, which are then sorted by `reps_toposort`.
pub fn cse_separate(
    ctx: &Context,
    r: &[(Expr, Expr)],
    e: &[Expr],
) -> Result<(Replacements, Vec<Expr>)> {
    let mut r = r.to_vec();
    let mut rest = Vec::new();
    for w in e {
        match w.node() {
            Node::Compound(Compound::Equality, a) if matches!(a[0].node(), Node::Symbol(_)) => {
                r.push((a[0].clone(), a[1].clone()));
            }
            _ => rest.push(w.clone()),
        }
    }
    Ok((reps_toposort(ctx, &r)?, rest))
}

/// `cse_release_variables(r, e)` for nonempty `r`: `(symbol, expr)` pairs,
/// with `(symbol, None)` once a symbol is no longer needed, and the
/// symbols `_0, _1, ...` standing for the expressions `e`.
#[allow(clippy::type_complexity)]
pub fn cse_release_variables(
    ctx: &Context,
    r: &[(Expr, Expr)],
    e: &[Expr],
) -> Result<(Vec<(Expr, Option<Expr>)>, Vec<Expr>)> {
    let s: Vec<Expr> = r.iter().map(|(k, _)| k.clone()).collect();
    let mut p: Vec<Expr> = r.iter().map(|(_, v)| v.clone()).collect();
    let esyms: Vec<Expr> = (0..e.len()).map(|i| ctx.symbol(&format!("_{i}"))).collect();
    let mut in_use: ExprSet = s.iter().cloned().collect();
    // Those with the most subexpressions first.
    let mut keyed: Vec<(i64, Expr, Expr)> = e
        .iter()
        .zip(&esyms)
        .map(|(x, sym)| {
            let ops: i64 = ctx
                .free_symbols(x)
                .iter()
                .filter(|f| in_use.contains(*f))
                .map(|f| {
                    let i = s.iter().position(|k| k == f).expect("in use");
                    ctx.count_ops(&p[i])
                })
                .sum();
            (-ops, x.clone(), sym.clone())
        })
        .collect();
    keyed.sort_by_key(|k| k.0);
    let mut syms: Vec<Expr> = keyed.iter().map(|k| k.2.clone()).collect();
    p.extend(keyed.into_iter().map(|k| k.1));
    let mut rv = Vec::new();
    let mut i = p.len();
    while i > 0 {
        i -= 1;
        let pi = p.pop().expect("one per index");
        let fs = ctx.free_symbols(&pi);
        let mut c: Vec<Expr> = in_use.iter().filter(|x| fs.contains(*x)).cloned().collect();
        if !c.is_empty() {
            c.sort_by_cached_key(to_str);
            rv.extend(c.iter().map(|x| (x.clone(), None)));
        }
        if i >= r.len() {
            rv.push((syms.pop().expect("one per expression"), Some(pi)));
        } else {
            rv.push((s[i].clone(), Some(pi)));
        }
        for x in &c {
            in_use.remove(x);
        }
    }
    rv.reverse();
    Ok((rv, esyms))
}
