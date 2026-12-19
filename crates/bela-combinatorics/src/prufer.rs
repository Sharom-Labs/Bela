//! Prufer sequences of labelled trees (SymPy's `prufer.Prufer`): the
//! conversions between a tree's edge list and its sequence, ranking, and
//! building the edges of a tree from runs of connected nodes.

use std::collections::{BTreeSet, HashMap};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

use crate::{Error, Result};

/// `to_prufer(tree, n)`.
pub fn to_prufer(tree: &[[i64; 2]], n: i64) -> Vec<i64> {
    to_prufer_steps(tree, n)
        .into_iter()
        .map(|(v, _)| v.unwrap_or(-1))
        .collect()
}

/// Sequence entries and removed-edge positions, so an object runtime can
/// replay the conversion's mutations without duplicating its mathematics.
pub fn to_prufer_steps(tree: &[[i64; 2]], n: i64) -> Vec<(Option<i64>, Option<usize>)> {
    let mut tree = tree.to_vec();
    let mut d: HashMap<i64, i64> = HashMap::new();
    for e in &tree {
        *d.entry(e[0]).or_default() += 1;
        *d.entry(e[1]).or_default() += 1;
    }
    let mut out = Vec::new();
    for _ in 0..(n - 2).max(0) {
        let mut x = n - 1;
        for c in 0..n {
            if d.get(&c).copied().unwrap_or(0) == 1 {
                x = c;
                break;
            }
        }
        let mut y = None;
        let mut found = tree.len().saturating_sub(1);
        for (k, e) in tree.iter().enumerate() {
            if x == e[0] {
                y = Some(e[1]);
            } else if x == e[1] {
                y = Some(e[0]);
            }
            if y.is_some() {
                found = k;
                break;
            }
        }
        out.push((y, if tree.is_empty() { None } else { Some(found) }));
        let y = y.unwrap_or(-1);
        for j in [x, y] {
            let v = d.entry(j).or_default();
            *v -= 1;
            if *v == 0 {
                d.remove(&j);
            }
        }
        if !tree.is_empty() {
            tree.remove(found);
        }
    }
    out
}

/// One element of a tree computed from a sequence: an entry of the
/// sequence or a counted node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Seq(i64),
    Count(i64),
}

impl Node {
    pub fn value(self) -> i64 {
        match self {
            Node::Seq(v) | Node::Count(v) => v,
        }
    }
}

/// `to_tree(prufer)`; each edge's nodes say where they came from (SymPy
/// keeps the sequence's own integers there).
pub fn to_tree(prufer: &[i64]) -> Vec<Vec<Node>> {
    let n = prufer.len() as i64 + 2;
    let mut d: HashMap<i64, i64> = HashMap::new();
    let deg = |d: &HashMap<i64, i64>, k: i64| d.get(&k).copied().unwrap_or(1);
    for &p in prufer {
        *d.entry(p).or_insert(1) += 1;
    }
    let mut tree = Vec::new();
    for &i in prufer {
        let mut j = n - 1;
        for c in 0..n {
            if deg(&d, c) == 1 {
                j = c;
                break;
            }
        }
        *d.entry(i).or_insert(1) -= 1;
        *d.entry(j).or_insert(1) -= 1;
        let (a, b) = (Node::Seq(i), Node::Count(j));
        tree.push(if b.value() < a.value() {
            vec![b, a]
        } else {
            vec![a, b]
        });
    }
    let last: Vec<i64> = (0..n).filter(|&k| deg(&d, k) == 1).collect();
    if last.is_empty() {
        tree.push(vec![Node::Count(0), Node::Count(1)]);
    } else {
        tree.push(last.into_iter().map(Node::Count).collect());
    }
    tree
}

/// `prufer_rank()`.
pub fn rank(prufer: &[i64], nodes: i64) -> BigInt {
    let mut r = BigInt::zero();
    let mut p = BigInt::from(1);
    for i in (0..(nodes - 2).max(0) as usize).rev() {
        r += &p * prufer[i];
        p *= nodes;
    }
    r
}

/// `Prufer.unrank(rank, n)`: the sequence.
pub fn unrank(rank: &BigInt, n: i64) -> Vec<i64> {
    let mut rank = rank.clone();
    let nn = BigInt::from(n);
    let k = (n - 2).max(0) as usize;
    let mut l = vec![0i64; k];
    for i in (0..k).rev() {
        let v = rank.mod_floor(&nn);
        l[i] = v.to_i64().unwrap();
        rank = (rank - v).div_floor(&nn);
    }
    l
}

/// `Prufer.edges(*runs)`: the edges joining consecutive nodes of the
/// runs, relabelled from 0, and the number of nodes.
pub fn edges(runs: &[Vec<i64>]) -> Result<(Vec<[i64; 2]>, i64)> {
    let mut e: BTreeSet<(i64, i64)> = BTreeSet::new();
    for r in runs {
        for w in r.windows(2) {
            let (a, b) = (w[0].min(w[1]), w[0].max(w[1]));
            e.insert((a, b));
        }
    }
    let mut got = BTreeSet::new();
    let (mut nmin, mut nmax): (Option<i64>, Option<i64>) = (None, None);
    let mut rv: Vec<[i64; 2]> = Vec::new();
    for &(a, b) in &e {
        got.insert(a);
        got.insert(b);
        nmin = Some(nmin.map_or(a, |m| m.min(a)));
        nmax = Some(nmax.map_or(b, |m| m.max(b)));
        rv.push([a, b]);
    }
    let (Some(nmin), Some(mut nmax)) = (nmin, nmax) else {
        return Err(Error::type_(
            "'NoneType' object cannot be interpreted as an integer",
        ));
    };
    let missing: Vec<i64> = (nmin..=nmax)
        .filter(|i| !got.contains(i))
        .map(|i| i + nmin)
        .collect();
    if missing.len() == 1 {
        return Err(Error::value(format!("Node {} is missing.", missing[0])));
    }
    if !missing.is_empty() {
        let items: Vec<String> = missing.iter().map(|m| m.to_string()).collect();
        return Err(Error::value(format!(
            "Nodes [{}] are missing.",
            items.join(", ")
        )));
    }
    if nmin != 0 {
        for ei in rv.iter_mut() {
            ei[0] -= nmin;
            ei[1] -= nmin;
        }
        nmax -= nmin;
    }
    rv.sort();
    Ok((rv, nmax + 1))
}

/// The number of nodes of a tree given by its edges, or SymPy's error for
/// missing nodes.
pub fn tree_nodes(edges: &[Vec<i64>]) -> Result<i64> {
    let nodes: BTreeSet<i64> = edges.iter().flatten().copied().collect();
    let n = nodes.iter().max().map_or(0, |m| m + 1);
    if n != nodes.len() as i64 {
        let missing: Vec<i64> = (0..n).filter(|i| !nodes.contains(i)).collect();
        if missing.len() == 1 {
            return Err(Error::value(format!("Node {} is missing.", missing[0])));
        }
        let items: Vec<String> = missing.iter().map(|m| m.to_string()).collect();
        return Err(Error::value(format!(
            "Nodes [{}] are missing.",
            items.join(", ")
        )));
    }
    Ok(n)
}
