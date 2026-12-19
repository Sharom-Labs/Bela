//! Canonicalization of tensor index permutations (SymPy's
//! `combinatorics/tensor_can.py`), with the brute-force canonicalizer and
//! graph certificates of `testutil.py`.
//!
//! A tensor product is a permutation `g` of its index slots (the last two
//! slots carry the sign); `canonicalize` returns the canonical
//! representative under the slot symmetries of the tensors and the
//! symmetries of the dummy indices, or `None` (SymPy's 0) when the tensor
//! is zero.

pub mod bsgs;
mod coset_rep;

use std::collections::HashSet;

use bsgs::{
    Sym, TensorType, dummy_sgs, gens_products, get_minimal_bsgs, get_transversals, is_minimal_bsgs,
};
pub use coset_rep::double_coset_can_rep;

use crate::group::dict::Transversal;
use crate::perm::{self, Af};
use crate::{Error, ErrorKind, Result};

/// `canonical_free(base, gens, g, num_free)`.
pub fn canonical_free(base: &[usize], gens: &[Af], g: &[usize], num_free: usize) -> Af {
    let size = g.len();
    if base.is_empty() {
        return g.to_vec();
    }
    let transversals: Vec<Transversal> = get_transversals(base, gens);
    let mut h = g.to_vec();
    for transv in &transversals {
        let mut h_i = vec![size; num_free];
        let mut s: Option<&Af> = None;
        for sk in transv.values() {
            let h1 = perm::rmul(&h, sk);
            let hi: Vec<usize> = (0..num_free)
                .map(|ix| h1.iter().position(|&x| x == ix).unwrap())
                .collect();
            if hi < h_i {
                h_i = hi;
                s = Some(sk);
            }
        }
        if let Some(s) = s {
            h = perm::rmul(&h, s);
        }
    }
    h
}

fn map_slots(size: usize, fixed: &[usize]) -> Vec<usize> {
    let mut res: Vec<usize> = (0..size).collect();
    let mut pos = 0;
    for (i, r) in res.iter_mut().enumerate() {
        if fixed.contains(&i) {
            continue;
        }
        *r = pos;
        pos += 1;
    }
    res
}

fn lift_sgens(size: usize, fixed: &[usize], free: &[usize], s: &[usize]) -> Af {
    let mut pairs: Vec<(usize, usize)> = fixed.iter().copied().zip(free.iter().copied()).collect();
    pairs.sort();
    let fd: Vec<usize> = pairs.into_iter().map(|p| p.1).collect();
    let num_free = free.len();
    let (mut j, mut k) = (0, 0);
    (0..size)
        .map(|i| {
            if fixed.contains(&i) {
                k += 1;
                fd[k - 1]
            } else {
                j += 1;
                s[j - 1] + num_free
            }
        })
        .collect()
}

/// One tensor type as `canonicalize` takes it: `(base, gens, n, sym)`.
#[derive(Clone, Debug)]
pub struct TensorSpec {
    pub base: Vec<usize>,
    pub gens: Vec<Af>,
    pub n: usize,
    pub sym: Sym,
}

/// The dummy indices and metric symmetries: one type or several.
#[derive(Clone, Debug)]
pub enum Metrics {
    One(Vec<usize>, Sym),
    Many(Vec<Vec<usize>>, Vec<Sym>),
}

/// `canonicalize(g, dummies, msym, *v)`: `Ok(None)` for SymPy's 0.
pub fn canonicalize(g: &[usize], metrics: &Metrics, v: &[TensorSpec]) -> Result<Option<Af>> {
    if let Metrics::Many(d, s) = metrics
        && d.len() != s.len()
    {
        return Err(Error::value(
            "dummies and msym must have the same number of elements",
        ));
    }
    let size = g.len();
    if v.is_empty() || v.iter().any(|t| t.gens.is_empty()) {
        return Err(Error {
            kind: crate::ErrorKind::Index,
            message: "list index out of range".into(),
        });
    }
    let mut v1: Vec<TensorType> = Vec::new();
    let mut specs = v.to_vec();
    for t in specs.iter_mut() {
        if !is_minimal_bsgs(&t.base, &t.gens) {
            match get_minimal_bsgs(&t.gens) {
                None => return canonicalize_naive(g, metrics, v),
                Some((b, gs)) => {
                    t.base = b;
                    t.gens = gs;
                }
            }
        }
        v1.push(TensorType {
            base: t.base.clone(),
            gens: t.gens.clone(),
            free: vec![Vec::new(); t.n],
            sym: t.sym,
        });
    }
    let (dummies, msym): (Vec<Vec<usize>>, Vec<Sym>) = match metrics {
        Metrics::One(d, s) => (vec![d.clone()], vec![*s]),
        Metrics::Many(d, s) => (d.clone(), s.clone()),
    };
    let flat: Vec<usize> = dummies.iter().flatten().copied().collect();
    if !flat.is_empty() && flat != (flat[0]..=flat[flat.len() - 1]).collect::<Vec<_>>() {
        return Err(Error::value("dummies is not valid"));
    }
    let (size1, sbase, sgens) = gens_products(&v1);
    if size != size1 {
        return Err(Error::value(format!(
            "g has size {size}, generators have size {size1}"
        )));
    }
    let free: Vec<usize> = (0..size - 2).filter(|i| !flat.contains(i)).collect();
    let num_free = free.len();
    let g1 = canonical_free(&sbase, &sgens, g, num_free);
    if flat.is_empty() {
        return Ok(Some(g1));
    }
    let sign = g1[g1.len() - 1] != size - 1;
    // SymPy rebuilds the types from the original (unminimized) BSGS.
    let mut start = 0;
    for (i, t) in v.iter().enumerate() {
        let len_tens = t.gens[0].len() - 2;
        let mut free_i = Vec::new();
        for _ in 0..t.n {
            let h = &g1[start..start + len_tens];
            let fr: Vec<usize> = free
                .iter()
                .filter_map(|k| h.iter().position(|x| x == k))
                .collect();
            free_i.push(fr);
            start += len_tens;
        }
        v1[i] = TensorType {
            base: t.base.clone(),
            gens: t.gens.clone(),
            free: free_i,
            sym: t.sym,
        };
    }
    let (size, sbase, sgens) = gens_products(&v1);
    let pos_free: Vec<usize> = (0..num_free)
        .map(|x| g1.iter().position(|&y| y == x).unwrap())
        .collect();
    let size_red = size - num_free;
    let mut g1_red: Af = g1
        .iter()
        .filter(|x| flat.contains(x))
        .map(|x| x - num_free)
        .collect();
    if sign {
        g1_red.extend([size_red - 1, size_red - 2]);
    } else {
        g1_red.extend([size_red - 2, size_red - 1]);
    }
    let ms = map_slots(size, &pos_free);
    let sbase_red: Vec<usize> = sbase
        .iter()
        .filter(|i| !pos_free.contains(i))
        .map(|&i| ms[i])
        .collect();
    let sgens_red: Vec<Af> = sgens
        .iter()
        .map(|y| {
            y.iter()
                .filter(|i| !pos_free.contains(i))
                .map(|&i| ms[i])
                .collect()
        })
        .collect();
    let dummies_red: Vec<Vec<usize>> = dummies
        .iter()
        .map(|y| y.iter().map(|x| x - num_free).collect())
        .collect();
    let transv_red = get_transversals(&sbase_red, &sgens_red);
    let g2 = double_coset_can_rep(
        &dummies_red,
        &msym,
        &sbase_red,
        &sgens_red,
        &transv_red,
        &g1_red,
    )?;
    Ok(g2.map(|g2| lift_sgens(size, &pos_free, &free, &g2)))
}

/// `canonicalize_naive(g, dummies, sym, *v)` (testutil): the minimum of
/// the double coset found by enumerating it.
pub fn canonicalize_naive(g: &[usize], metrics: &Metrics, v: &[TensorSpec]) -> Result<Option<Af>> {
    let v1: Vec<TensorType> = v
        .iter()
        .map(|t| TensorType {
            base: t.base.clone(),
            gens: t.gens.clone(),
            free: vec![Vec::new(); t.n],
            sym: t.sym,
        })
        .collect();
    let (size, _sbase, sgens) = gens_products(&v1);
    let (dummies, sym) = match metrics {
        Metrics::One(d, s) => (vec![d.clone()], vec![*s]),
        Metrics::Many(..) => {
            return Err(Error::type_(
                "unsupported operand type(s) for +: 'list' and 'int'",
            ));
        }
    };
    let mut dgens = Vec::new();
    for (d, s) in dummies.iter().zip(&sym) {
        dgens.extend(dummy_sgs(d, *s, size - 2)?);
    }
    let mut sg = bsgs::group_of(sgens);
    let mut dg = bsgs::group_of(dgens);
    let dlist = dg.generate_schreier_sims();
    let mut st: HashSet<Af> = HashSet::new();
    for s in sg.generate_schreier_sims() {
        let h = perm::rmul(g, &s);
        for d in &dlist {
            st.insert(perm::rmul(d, &h));
        }
    }
    let mut a: Vec<Af> = st.into_iter().collect();
    a.sort();
    let mut prev = vec![0usize; size];
    for h in &a {
        let n = h.len();
        if n >= 2
            && prev.len() >= 2
            && h[..n - 2] == prev[..prev.len() - 2]
            && h[n - 1] != prev[prev.len() - 1]
        {
            return Ok(None);
        }
        prev = h.clone();
    }
    Ok(a.into_iter().next())
}

/// `graph_certificate(gr)` (testutil): a canonical form of an undirected
/// graph given as `(vertex, neighbours)` in the dict's order.
pub fn graph_certificate(gr: &[(usize, Vec<usize>)]) -> Result<Option<Af>> {
    // Malformed adjacency lists fail as the reference does: unknown or
    // out-of-range vertices index past a list, a neighbour listed in only one
    // direction fails its index-count assertion or overflows the degree
    // histogram sized by the first vertex.
    let index_error = || Error {
        kind: ErrorKind::Index,
        message: "list index out of range".into(),
    };
    let mut items = gr.to_vec();
    items.sort_by_key(|x| std::cmp::Reverse(x.1.len()));
    let mut pvert = vec![0usize; items.len()];
    for (i, x) in items.iter().enumerate() {
        *pvert.get_mut(x.0).ok_or_else(|| Error {
            kind: ErrorKind::Index,
            message: "list assignment index out of range".into(),
        })? = i;
    }
    let num_indices: usize = items.iter().map(|x| x.1.len()).sum();
    let mut vertices: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    let mut i = 0;
    for (v, neigh) in &items {
        for v2 in neigh {
            let (p, p2) = (pvert[*v], *pvert.get(*v2).ok_or_else(index_error)?);
            if p < p2 {
                vertices[p].push(i);
                vertices[p2].push(i + 1);
                i += 2;
            }
        }
    }
    let mut g: Af = vertices.iter().flatten().copied().collect();
    if g.len() != num_indices {
        return Err(Error::value("AssertionError: "));
    }
    g.extend([num_indices, num_indices + 1]);
    let mut vlen = vec![0usize; vertices.first().ok_or_else(index_error)?.len() + 1];
    for neigh in &vertices {
        *vlen.get_mut(neigh.len()).ok_or_else(index_error)? += 1;
    }
    let mut v = Vec::new();
    for (i, &n) in vlen.iter().enumerate() {
        if n > 0 {
            let (base, gens) = bsgs::symmetric_group_sgs(i, false);
            v.push(TensorSpec {
                base,
                gens,
                n,
                sym: Some(0),
            });
        }
    }
    v.reverse();
    let dummies: Vec<usize> = (0..num_indices).collect();
    canonicalize(&g, &Metrics::One(dummies, Some(0)), &v)
}
