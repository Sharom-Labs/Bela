//! Indexed-specific adaptation at existing engine boundaries. No replacement
//! scalar differentiation, series or summation algorithms are introduced.
use super::{Kind, kind};
use crate::assume::Fact;
use crate::hash::{ExprMap, ExprSet};
use crate::{Compound, Expr, Node, Result};

pub fn contains(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| kind(n).is_some())
}
/// Subs._eval_derivative's compound-free-symbol masking. An indexed element
/// carries its base and index symbols, but those are not independent when
/// that whole element is bound by Subs.
pub fn independent_free(f: &Expr, variables: &[Expr]) -> ExprSet {
    let c = f.context();
    let efree = c.free_symbols(f);
    let compound: ExprSet = efree
        .iter()
        .filter(|i| c.free_symbols(i).len() > 1)
        .cloned()
        .collect();
    let mut map = ExprMap::default();
    let mut dummies = ExprSet::default();
    for i in &compound {
        let d = c.new_dummy(None, &[]);
        map.insert(i.clone(), d.clone());
        dummies.insert(d);
    }
    let masked = c.xreplace_one(f, &map);
    let mut free = c.free_symbols(&masked);
    free.retain(|i| !dummies.contains(i));
    free.extend(compound.iter().cloned());
    for v in variables {
        free.remove(v);
    }
    let extra: Vec<_> = free.intersection(&compound).cloned().collect();
    for i in extra {
        free.extend(c.free_symbols(&i));
    }
    free
}
/// Idx is a bound-variable expression, not a Symbol. Feed the established
/// summation engine a dummy with its integer assumptions and restore it.
pub fn limits_doit(e: &Expr, deep: bool) -> Result<Option<Expr>> {
    if !matches!(
        e.node(),
        Node::Compound(Compound::Sum | Compound::Product, _)
    ) {
        return Ok(None);
    }
    let c = e.context();
    let mut map = ExprMap::default();
    for l in &e.args()[1..] {
        if kind(&l.args()[0]) == Some(Kind::Idx) {
            map.insert(
                l.args()[0].clone(),
                c.new_dummy(None, &[(Fact::Integer, true)]),
            );
        }
    }
    if map.is_empty() {
        return Ok(None);
    }
    let n = c.xreplace_one(e, &map);
    let r = c.limits_doit(&n, deep)?;
    let reverse = map.into_iter().map(|(a, b)| (b, a)).collect();
    Ok(Some(c.xreplace_one(&r, &reverse)))
}

/// `e` with a plain integer dummy for each `Idx` that is a parameter of it,
/// and the map back; `None` without one. An `Idx` holds a symbol and a range,
/// which the algorithms for symbols would look into. An `Indexed` element is
/// one parameter as a whole. What depends on a variable bound in `e`, or on one
/// of an integral, stays; the variable of an indefinite integral itself doesn't.
pub fn without_index_parameters(e: &Expr) -> Option<(Expr, ExprMap<Expr>)> {
    let nodes = crate::traverse::post_order(std::slice::from_ref(e));
    if !nodes.iter().any(|n| kind(n) == Some(Kind::Idx)) {
        return None;
    }
    let (mut bound, mut variables) = (vec![], vec![]);
    for n in &nodes {
        bound.extend(crate::build::binder::bound_names(n).ok()?);
        // The variable of an indefinite integral is free in it.
        if let Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, a) = n.node() {
            variables.extend(
                a[1..]
                    .iter()
                    .filter_map(|limit| limit.args().first().cloned()),
            );
        }
    }
    let c = e.context();
    let (mut map, mut back) = (ExprMap::default(), ExprMap::default());
    for n in nodes {
        let facts = match kind(&n) {
            Some(Kind::Idx) => {
                let known = crate::assume::facts(&n);
                let mut facts = vec![(Fact::Integer, true)];
                if known.positive() == Some(true) {
                    facts.push((Fact::Positive, true));
                } else if known.nonnegative() == Some(true) {
                    facts.push((Fact::Nonnegative, true));
                }
                facts
            }
            Some(Kind::Indexed) => Fact::ALL
                .iter()
                .filter_map(|&fact| crate::assume::ask(&n, fact).map(|value| (fact, value)))
                .collect(),
            _ => continue,
        };
        if bound.iter().any(|x| crate::traverse::has(&n, x))
            || variables
                .iter()
                .any(|x| n != *x && crate::traverse::has(&n, x))
        {
            continue;
        }
        let name = match kind(&n) {
            Some(Kind::Idx) => n.args()[0].to_string(),
            _ => n.to_string(),
        };
        let parameter = c.new_dummy(Some(&name), &facts);
        back.insert(parameter.clone(), n.clone());
        map.insert(n, parameter);
    }
    if map.is_empty() {
        return None;
    }
    Some((c.xreplace_one(e, &map), back))
}

/// Restore an indexed expansion variable. Order nodes are already normalized
/// in the dummy variable, so restoring their metadata must not evaluate their
/// scalar asymptotic engine a second time.
fn restore(e: &Expr, map: &ExprMap<Expr>) -> Result<Expr> {
    let c = e.context();
    let mut memo: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let r = if let Some(v) = map.get(&n) {
            v.clone()
        } else {
            let args = n.args().iter().map(|a| memo[a].clone()).collect();
            if matches!(n.node(), Node::Compound(Compound::Order, _)) {
                c.rebuild_raw(n.node(), args)
            } else {
                c.rebuild(n.node(), args)?
            }
        };
        memo.insert(n, r);
    }
    Ok(memo[e].clone())
}
pub fn order(e: &Expr, vp: &[(Expr, Expr)]) -> Result<Expr> {
    let c = e.context();
    let mut map = ExprMap::default();
    for (v, _) in vp {
        if kind(v).is_some() {
            map.insert(v.clone(), c.new_dummy(None, &[]));
        }
    }
    let expr = c.xreplace_one(e, &map);
    let pairs = vp
        .iter()
        .map(|(v, p)| (map.get(v).unwrap_or(v).clone(), c.xreplace_one(p, &map)))
        .collect::<Vec<_>>();
    let r = c.order(&expr, Some(&pairs))?;
    let reverse = map.into_iter().map(|(a, b)| (b, a)).collect();
    restore(&r, &reverse)
}
#[allow(clippy::too_many_arguments)]
pub fn series(
    e: &Expr,
    x: &Expr,
    x0: &Expr,
    n: i64,
    dir: &str,
    logx: Option<&Expr>,
    cdir: &Expr,
) -> Result<Expr> {
    let c = e.context();
    let d = c.new_dummy(None, &[]);
    let map = [(x.clone(), d.clone())].into_iter().collect();
    let r = c.series(&c.xreplace_one(e, &map), Some(&d), x0, n, dir, logx, cdir)?;
    restore(&r, &[(d, x.clone())].into_iter().collect())
}

pub fn order_contains(o: &Expr, e: &Expr) -> Result<Option<bool>> {
    let c = o.context();
    let mut map = ExprMap::default();
    for p in &o.args()[1..] {
        let v = &p.args()[0];
        if kind(v).is_some() {
            map.insert(v.clone(), c.new_dummy(None, &[]));
        }
    }
    c.order_contains(&c.xreplace_one(o, &map), &c.xreplace_one(e, &map))
}

/// Indexed differentiation generates products of discrete identity factors.
/// SymPy's KroneckerDelta._eval_power makes their positive integer powers
/// idempotent. Apply that rule locally to indexed derivative results; do not
/// alter the existing scalar Pow engine or unrelated KroneckerDelta users.
pub fn derivative_result(e: &Expr) -> Expr {
    let c = e.context();
    let mut map = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        if let crate::Node::Pow([b, p]) = n.node() {
            if matches!(b.node(), crate::Node::Func(crate::Func::KroneckerDelta, _))
                && crate::assume::ask(p, crate::assume::Fact::Integer) == Some(true)
                && crate::assume::ask(p, crate::assume::Fact::Positive) == Some(true)
            {
                map.insert(n.clone(), b.clone());
            }
        }
    }
    c.xreplace_one(e, &map)
}

pub fn is_meromorphic(e: &Expr, x: &Expr) -> Option<bool> {
    if e == x || !e.context().has_free(e, x) {
        Some(true)
    } else {
        None
    }
}
