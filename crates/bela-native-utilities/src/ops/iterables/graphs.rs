//! The graph algorithms of `sympy.utilities.iterables`:
//! `topological_sort`, `strongly_connected_components` and
//! `connected_components` of a graph `(V, E)`.

use bela_combinatorics::iterables::sequences;

use super::{Index, pick, sorted_by};
use crate::context::Ctx;
use crate::context::readers::{list, unpack, value_error};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

type Graph = (Vec<Value>, Vec<(Value, Value)>);

/// `V, E = graph`, the edges as pairs.
fn graph(ctx: &Ctx<'_>, g: &Value) -> Result<Graph> {
    let ve = unpack(ctx, g, 2)?;
    let mut edges = vec![];
    for e in list(ctx, &ve[1])? {
        let uv = unpack(ctx, &e, 2)?;
        edges.push((uv[0].clone(), uv[1].clone()));
    }
    Ok((list(ctx, &ve[0])?, edges))
}

pub static TOPOLOGICAL_SORT: Op = Op::function(
    "topological_sort",
    "sympy.utilities.iterables.topological_sort",
    &[pos("graph", Ty::Any), opt("key", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let key = a.value(1);
        let (v, edges) = graph(ctx, &a.value(0))?;
        let mut vs = Index::default();
        // `S = set(V)` less the vertices with an incoming edge.
        let mut start = vec![];
        for x in &v {
            let i = vs.add(ctx, x)?;
            if !start.contains(&i) {
                start.push(i);
            }
        }
        let mut idx_edges = Vec::with_capacity(edges.len());
        for (a, b) in &edges {
            let (ia, ib) = (vs.add(ctx, a)?, vs.add(ctx, b)?);
            start.retain(|&i| i != ib);
            idx_edges.push((ia, ib));
        }
        let keys: Vec<Value> = if key.is_none() {
            vs.keys.clone()
        } else {
            vs.keys
                .iter()
                .map(|x| ctx.call_value(&key, vec![x.clone()]))
                .collect::<Result<_>>()?
        };
        // `sorted(S, key=key, reverse=True)`.
        let start = sorted_by(start, |&x, &y| ctx.host.compare("<", &keys[y], &keys[x]))?;
        let order = sequences::topological_sort(start, &idx_edges, |x, y| {
            ctx.host.compare(">", &keys[x], &keys[y])
        })?;
        match order {
            None => Err(value_error("cycle detected")),
            Some(order) => Ok(Value::List(pick(&vs.keys, order))),
        }
    },
);

/// SymPy's `strongly_connected_components((V, edges))`.
fn components(ctx: &Ctx<'_>, v: &[Value], edges: &[(Value, Value)]) -> Result<Value> {
    let mut vs = Index::default();
    for x in v {
        vs.add(ctx, x)?;
    }
    let vertex = |x: &Value| -> Result<usize> {
        match vs.find(ctx, x)? {
            Some(i) => Ok(i),
            None => Err(NativeError::Key {
                key: x.clone(),
                message: ctx.host.to_str(x)?,
            }),
        }
    };
    // `Gmap[v1].append(v2)` looks up every `v1` before any `v2` is reached.
    let mut gmap: Vec<Vec<usize>> = vec![vec![]; vs.keys.len()];
    let mut sources = Vec::with_capacity(edges.len());
    for (a, _) in edges {
        sources.push(vertex(a)?);
    }
    for ((_, b), ia) in edges.iter().zip(sources) {
        gmap[ia].push(vertex(b)?);
    }
    Ok(Value::List(
        sequences::strongly_connected_components(&gmap)
            .into_iter()
            .map(|c| Value::List(pick(&vs.keys, c)))
            .collect(),
    ))
}

pub static STRONGLY_CONNECTED_COMPONENTS: Op = Op::function(
    "iterables.strongly_connected_components",
    "sympy.utilities.iterables.strongly_connected_components",
    &[pos("G", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (v, edges) = graph(ctx, &a.value(0))?;
        components(ctx, &v, &edges)
    },
);

pub static CONNECTED_COMPONENTS: Op = Op::function(
    "iterables.connected_components",
    "sympy.utilities.iterables.connected_components",
    &[pos("G", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (v, edges) = graph(ctx, &a.value(0))?;
        let both: Vec<(Value, Value)> = edges
            .into_iter()
            .flat_map(|(a, b)| [(a.clone(), b.clone()), (b, a)])
            .collect();
        components(ctx, &v, &both)
    },
);
