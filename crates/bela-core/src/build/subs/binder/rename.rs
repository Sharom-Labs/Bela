//! Renaming of bound and free variables by the table of a [`Binder`].

use super::{Binder, Place};
use crate::assume::{Fact, commutes};
use crate::hash::ExprMap;
use crate::recursion::nested;
use crate::subs::xreplace;
use crate::traverse::post_order;
use crate::{Compound, Expr, Node, Result};

/// `args` with the expressions at some places changed (the insides of
/// variables change with the variables).
pub(crate) fn put(
    args: &[Expr],
    changes: impl Iterator<Item = (Place, Expr)>,
) -> Result<Vec<Expr>> {
    let mut out = args.to_vec();
    let mut tuples: Vec<(usize, Vec<Expr>)> = Vec::new();
    for (place, value) in changes {
        match place {
            Place::Within(_) => {}
            Place::Arg(i) => out[i] = value,
            Place::Item(i, k) => {
                let n = tuples.iter().position(|(j, _)| *j == i).unwrap_or_else(|| {
                    tuples.push((i, args[i].args().to_vec()));
                    tuples.len() - 1
                });
                tuples[n].1[k] = value;
            }
        }
    }
    for (i, items) in tuples {
        if items.as_slice() != args[i].args() {
            out[i] = args[i].context().tuple(&items)?;
        }
    }
    Ok(out)
}

pub(super) fn rebuild(e: &Expr, args: Vec<Expr>) -> Result<Expr> {
    if args.as_slice() == e.args() {
        return Ok(e.clone());
    }
    e.context().rebuild(e.node(), args)
}

/// `e` with every occurrence of the keys of `map` replaced.
pub fn replace(e: &Expr, map: &ExprMap<Expr>) -> Result<Expr> {
    if map.is_empty() {
        return Ok(e.clone());
    }
    Ok(xreplace(std::slice::from_ref(e), map)?.remove(0))
}

/// A dummy that stands for `name`, with its name and what is known of it.
pub fn fresh(name: &Expr) -> Result<Expr> {
    let c = name.context();
    match name.node() {
        Node::Symbol(s) => c.dummy(Some(s.name()), s.assumptions(), None),
        node => {
            let text = match node {
                Node::Apply(head, _) => head.name().to_owned(),
                _ => crate::display::to_str(name),
            };
            c.dummy(Some(&text), &[(Fact::Commutative, commutes(name))], None)
        }
    }
}

/// `e` with the free occurrences of each key of `map` replaced by its
/// value, a dummy nothing in `e` binds.
pub fn rename_free(e: &Expr, map: &ExprMap<Expr>) -> Result<Expr> {
    if map.is_empty() {
        return Ok(e.clone());
    }
    for n in post_order(std::slice::from_ref(e)) {
        if let Some(b) = Binder::of(&n)?
            && b.names.iter().any(|n| map.contains_key(&n.symbol))
        {
            return rename_below(e, map, &mut ExprMap::default());
        }
    }
    replace(e, map)
}

fn rename_below(e: &Expr, map: &ExprMap<Expr>, memo: &mut ExprMap<Expr>) -> Result<Expr> {
    if let Some(done) = map.get(e).or_else(|| memo.get(e)) {
        return Ok(done.clone());
    }
    if e.args().is_empty() {
        return Ok(e.clone());
    }
    let out = nested(|| {
        let hidden =
            |b: &Binder, i: usize| !b.names[i].is_point() && map.contains_key(&b.names[i].symbol);
        let args = match Binder::of(e)? {
            Some(b) if (0..b.names.len()).any(|i| hidden(&b, i)) => {
                let mut changes = Vec::new();
                for part in &b.parts {
                    let old = b.at(e.args(), part.place);
                    let mut visible = map.clone();
                    for &i in &part.scope {
                        if hidden(&b, i) {
                            visible.remove(&b.names[i].symbol);
                        }
                    }
                    changes.push((part.place, rename_free(old, &visible)?));
                }
                for (place, names) in &b.slots {
                    if names.iter().all(|&i| b.names[i].is_point()) {
                        changes.push((*place, replace(b.at(e.args(), *place), map)?));
                    }
                }
                put(e.args(), changes.into_iter())?
            }
            _ => e
                .args()
                .iter()
                .map(|a| rename_below(a, map, memo))
                .collect::<Result<_>>()?,
        };
        rebuild(e, args)
    })??;
    memo.insert(e.clone(), out.clone());
    Ok(out)
}

/// The variables that the binders of `e` (a replacement template) bind and
/// that are not free there, as written: symbols or pattern variables.
pub fn bound_names(e: &Expr) -> Result<Vec<Expr>> {
    let mut out = Vec::new();
    for n in post_order(std::slice::from_ref(e)) {
        if let Some(b) = Binder::of(&n)? {
            for name in b.names {
                if !name.is_point() && !out.contains(&name.symbol) {
                    out.push(name.symbol);
                }
            }
        }
    }
    Ok(out)
}

/// The subexpressions of `e` whose binder has the variable `name`.
pub fn binders_of(e: &Expr, name: &Expr) -> Result<Vec<Expr>> {
    let mut out = Vec::new();
    for n in post_order(std::slice::from_ref(e)) {
        if Binder::of(&n)?.is_some_and(|b| b.names.iter().any(|x| x.symbol == *name)) {
            out.push(n);
        }
    }
    Ok(out)
}

/// `e` with the bound variable `from` renamed to the dummy `to` in every
/// binder that has it. Free occurrences stay.
pub fn rename_bound(e: &Expr, from: &Expr, to: &Expr) -> Result<Expr> {
    if e.args().is_empty() {
        return Ok(e.clone());
    }
    nested(|| {
        let map: ExprMap<Expr> = [(from.clone(), to.clone())].into_iter().collect();
        let args = match Binder::of(e)? {
            Some(b) if b.names.iter().any(|n| !n.is_point() && n.symbol == *from) => {
                let mut changes = Vec::new();
                for part in &b.parts {
                    let inner = rename_bound(b.at(e.args(), part.place), from, to)?;
                    let reached = part.scope.iter().any(|&i| b.names[i].symbol == *from);
                    changes.push((
                        part.place,
                        if reached {
                            replace(&inner, &map)?
                        } else {
                            inner
                        },
                    ));
                }
                for (place, _) in &b.slots {
                    changes.push((*place, replace(b.at(e.args(), *place), &map)?));
                }
                put(e.args(), changes.into_iter())?
            }
            _ => e
                .args()
                .iter()
                .map(|a| rename_bound(a, from, to))
                .collect::<Result<_>>()?,
        };
        rebuild(e, args)
    })?
}

/// `e`, whose binding structure is `binder`, with the variables `to`
/// (numbers of them, and dummies nothing in `e` has) renamed. A renamed
/// variable that also named the point of evaluation leaves it stated:
/// `Integral(_x*y, (_x, x))`, `Subs(Derivative(f(_x), _x), _x, x)`.
pub(crate) fn rename_own(e: &Expr, binder: &Binder, to: &[(usize, Expr)]) -> Result<Expr> {
    rename_own_and(e, binder, to, &ExprMap::default())
}

/// [`rename_own`], with the keys of `with` also replaced where a renamed
/// variable reaches.
pub(super) fn rename_own_and(
    e: &Expr,
    binder: &Binder,
    to: &[(usize, Expr)],
    with: &ExprMap<Expr>,
) -> Result<Expr> {
    let args = e.args();
    let new = |i: usize| to.iter().find(|(j, _)| *j == i).map(|(_, d)| d);
    // The names meaning a renamed variable where `scope` reaches.
    let meant = |scope: &[usize]| {
        let mut seen = Vec::with_capacity(scope.len());
        let mut map = ExprMap::default();
        for &i in scope {
            let name = &binder.names[i].symbol;
            if seen.contains(&name) {
                continue;
            }
            seen.push(name);
            if let Some(d) = new(i) {
                map.insert(name.clone(), d.clone());
                map.extend(with.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        map
    };
    let mut changes = Vec::new();
    for part in &binder.parts {
        let value = binder.at(args, part.place);
        changes.push((part.place, rename_free(value, &meant(&part.scope))?));
    }
    for (place, held) in &binder.slots {
        let map = held
            .iter()
            .filter_map(|&i| Some((binder.names[i].symbol.clone(), new(i)?.clone())))
            .collect();
        changes.push((*place, replace(binder.at(args, *place), &map)?));
    }
    let mut args = put(args, changes.into_iter())?;
    let c = e.context();
    let (mut moved, mut points) = (Vec::new(), Vec::new());
    for (i, name) in binder.names.iter().enumerate() {
        let (Some(dummy), Some(reach)) = (new(i), &name.point) else {
            continue;
        };
        let point = rename_free(&name.symbol, &meant(reach))?;
        if matches!(e.node(), Node::Compound(Compound::Derivative, _)) {
            moved.push(dummy.clone());
            points.push(point);
        } else {
            args[i + 1] = c.tuple(&[dummy.clone(), point])?;
        }
    }
    let node = rebuild(e, args)?;
    if moved.is_empty() {
        Ok(node)
    } else {
        c.subs_node(&node, &moved, &points)
    }
}
