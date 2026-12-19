//! `_IndexStructure`: the free and dummy (contracted) indices of a tensor
//! expression, the names of the dummies, and the permutation forms
//! `canon_bp` works with.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

use bela_combinatorics::perm::Af;
use bela_combinatorics::tensor_can::TensorSpec;

use super::{cmp_index, index_type, is_up, name, value_error};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// Positions of the dummy indices, grouped.
type Dummies = Vec<Vec<usize>>;
/// `(upper, lower)` positions of each dummy pair.
type DumPairs = Vec<(usize, usize)>;

/// `_IndexStructure(free, dum, index_types, indices)`.
#[derive(Clone, Debug)]
pub struct IndexStructure {
    /// `(index, position)` of the free indices.
    pub free: Vec<(Expr, usize)>,
    /// `(contravariant position, covariant position)` of the dummies.
    pub dum: Vec<(usize, usize)>,
    pub index_types: Vec<Expr>,
    pub indices: Vec<Expr>,
}

/// Sort `(index, position)` pairs as Python sorts the tuples.
pub fn sort_free(free: &mut [(Expr, usize)]) {
    free.sort_by(|a, b| cmp_index(&a.0, &b.0).then(a.1.cmp(&b.1)));
}

impl IndexStructure {
    pub fn new(
        free: Vec<(Expr, usize)>,
        mut dum: Vec<(usize, usize)>,
        index_types: Vec<Expr>,
        indices: Vec<Expr>,
    ) -> IndexStructure {
        dum.sort_by_key(|x| x.0);
        IndexStructure {
            free,
            dum,
            index_types,
            indices,
        }
    }

    pub fn ext_rank(&self) -> usize {
        self.free.len() + 2 * self.dum.len()
    }

    /// `_IndexStructure.from_indices(*indices)`.
    pub fn from_indices(indices: &[Expr]) -> Result<IndexStructure> {
        let (free, mut dum) = free_dum_from_indices(indices)?;
        let index_types = indices.iter().map(|i| index_type(i).clone()).collect();
        let indices = replace_dummy_names(indices, &free, &mut dum)?;
        Ok(IndexStructure::new(free, dum, index_types, indices))
    }

    /// `_IndexStructure.from_components_free_dum(components, free, dum)`.
    pub fn from_components_free_dum(
        components: &[Expr],
        free: Vec<(Expr, usize)>,
        dum: Vec<(usize, usize)>,
    ) -> Result<IndexStructure> {
        let mut index_types = vec![];
        for c in components {
            index_types.extend(super::head_index_types(c));
        }
        let mut dum = dum;
        let indices = generate_indices(&free, &mut dum, &index_types)?;
        Ok(IndexStructure::new(free, dum, index_types, indices))
    }

    /// `get_free_indices()`: the free indices by position.
    pub fn get_free_indices(&self) -> Vec<Expr> {
        let mut f = self.free.clone();
        f.sort_by_key(|x| x.1);
        f.into_iter().map(|x| x.0).collect()
    }

    fn sorted_free_for_canon(&self) -> Vec<(Expr, usize)> {
        let mut f = self.free.clone();
        f.sort_by(|a, b| cmp_index(&a.0, &b.0));
        f
    }

    fn sorted_dum_for_canon(&self) -> Vec<(usize, usize)> {
        let mut d = self.dum.clone();
        d.sort_by_key(|x| x.0);
        d
    }

    /// `indices_canon_args()`: `(g, dummies, msym)` for `canonicalize`.
    pub fn indices_canon_args(&self) -> Result<(Af, Dummies, Vec<Option<i64>>)> {
        let n = self.ext_rank();
        let mut g: Vec<Option<usize>> = vec![None; n];
        for (i, (_, ipos)) in self.sorted_free_for_canon().iter().enumerate() {
            g[*ipos] = Some(i);
        }
        let mut pos = self.free.len();
        let mut j = self.free.len();
        let mut dummies: Vec<Vec<usize>> = vec![];
        let mut prev: Option<Expr> = None;
        let mut a: Vec<usize> = vec![];
        let mut msym: Vec<Option<i64>> = vec![];
        for (p1, p2) in self.sorted_dum_for_canon() {
            g[p1] = Some(j);
            g[p2] = Some(j + 1);
            j += 2;
            let typ = &self.index_types[p1];
            if prev.as_ref() != Some(typ) {
                if !a.is_empty() {
                    dummies.push(std::mem::take(&mut a));
                }
                a = vec![pos, pos + 1];
                prev = Some(typ.clone());
                msym.push(metric_msym(typ)?);
            } else {
                a.extend([pos, pos + 1]);
            }
            pos += 2;
        }
        if !a.is_empty() {
            dummies.push(a);
        }
        let mut g: Af = g
            .into_iter()
            .map(|x| x.ok_or_else(|| Error::Type("invalid index structure".into())))
            .collect::<Result<_>>()?;
        g.extend([n, n + 1]);
        Ok((g, dummies, msym))
    }

    fn lex_permutation(&self) -> Result<Af> {
        Ok(self.indices_canon_args()?.0)
    }

    /// `perm2tensor(g)`: the structure of the tensor of permutation `g`.
    pub fn perm2tensor(&self, g: &[usize]) -> Result<IndexStructure> {
        let sorted_free: Vec<Expr> = self
            .sorted_free_for_canon()
            .into_iter()
            .map(|x| x.0)
            .collect();
        let p = self.lex_permutation()?;
        let rank = self.ext_rank();
        let mut lex_types: Vec<Option<Expr>> = vec![None; rank];
        let mut lex_indices: Vec<Option<Expr>> = vec![None; rank];
        for i in 0..rank {
            lex_types[p[i]] = Some(self.index_types[i].clone());
            lex_indices[p[i]] = Some(self.indices[i].clone());
        }
        let nfree = sorted_free.len();
        let mut dum: Vec<(Option<usize>, Option<usize>)> = vec![(None, None); (rank - nfree) / 2];
        let mut free = vec![];
        let mut index_types = vec![];
        let mut indices = vec![];
        for (i, &gi) in g[..rank].iter().enumerate() {
            index_types.push(lex_types[gi].clone().unwrap());
            indices.push(lex_indices[gi].clone().unwrap());
            if gi < nfree {
                free.push((sorted_free[gi].clone(), i));
            } else {
                let j = gi - nfree;
                let (idum, cov) = (j / 2, j % 2);
                if cov == 1 {
                    dum[idum].1 = Some(i);
                } else {
                    dum[idum].0 = Some(i);
                }
            }
        }
        let dum = dum
            .into_iter()
            .map(|(a, b)| (a.unwrap_or(0), b.unwrap_or(0)))
            .collect();
        Ok(IndexStructure::new(free, dum, index_types, indices))
    }
}

/// `metric_symmetry_to_msym(typ.metric)`.
fn metric_msym(typ: &Expr) -> Result<Option<i64>> {
    let ctx = typ.context();
    let Some(m) = super::index::metric(typ)? else {
        return Ok(None);
    };
    let sym = super::head_symmetry(&m);
    if *sym == super::symmetry::fully_symmetric(&ctx, 2)? {
        return Ok(Some(0));
    }
    if *sym == super::symmetry::fully_symmetric(&ctx, -2)? {
        return Ok(Some(1));
    }
    Ok(None)
}

/// `_IndexStructure._free_dum_from_indices(*indices)`.
pub fn free_dum_from_indices(indices: &[Expr]) -> Result<(Vec<(Expr, usize)>, DumPairs)> {
    if indices.len() == 1 {
        return Ok((vec![(indices[0].clone(), 0)], vec![]));
    }
    let mut free = vec![true; indices.len()];
    let mut seen: Vec<((String, Expr), (bool, usize))> = vec![];
    let mut dum = vec![];
    for (i, index) in indices.iter().enumerate() {
        let key = (name(index), index_type(index).clone());
        let contr = is_up(index);
        if let Some((_, (is_contr, pos))) = seen.iter().find(|(k, _)| *k == key) {
            let (is_contr, pos) = (*is_contr, *pos);
            if is_contr {
                if contr {
                    return Err(value_error(format!(
                        "two equal contravariant indices in slots {pos} and {i}"
                    )));
                }
            } else if !contr {
                return Err(value_error(format!(
                    "two equal covariant indices in slots {pos} and {i}"
                )));
            }
            free[pos] = false;
            free[i] = false;
            if contr {
                dum.push((i, pos));
            } else {
                dum.push((pos, i));
            }
        } else {
            seen.push((key, (contr, i)));
        }
    }
    let mut f: Vec<(Expr, usize)> = indices
        .iter()
        .enumerate()
        .filter(|(i, _)| free[*i])
        .map(|(i, x)| (x.clone(), i))
        .collect();
    sort_free(&mut f);
    Ok((f, dum))
}

/// `_get_generator_for_dummy_indices(free)`: the next dummy names per type,
/// after those the free indices already take.
pub struct DummyNames {
    counters: HashMap<Expr, usize>,
}

impl DummyNames {
    pub fn new<'a>(free: impl IntoIterator<Item = &'a Expr>) -> Result<DummyNames> {
        let mut counters: HashMap<Expr, usize> = HashMap::new();
        for indx in free {
            let n = name(indx);
            let typ = index_type(indx);
            let parts: Vec<&str> = n.split('_').collect();
            if parts[0] == super::dummy_name(typ) {
                let num = parts
                    .get(1)
                    .ok_or_else(|| Error::Index("list index out of range".into()))?
                    .parse::<i64>()
                    .map_err(|_| {
                        value_error(format!(
                            "invalid literal for int() with base 10: '{}'",
                            parts[1]
                        ))
                    })?;
                let c = counters.entry(typ.clone()).or_insert(0);
                *c = (*c).max((num + 1).max(0) as usize);
            }
        }
        Ok(DummyNames { counters })
    }

    /// The next dummy name of the type.
    pub fn next(&mut self, typ: &Expr) -> String {
        let c = self.counters.entry(typ.clone()).or_insert(0);
        let n = *c;
        *c += 1;
        format!("{}_{n}", super::dummy_name(typ))
    }
}

/// `_IndexStructure._replace_dummy_names(indices, free, dum)`.
pub fn replace_dummy_names(
    indices: &[Expr],
    free: &[(Expr, usize)],
    dum: &mut [(usize, usize)],
) -> Result<Vec<Expr>> {
    dum.sort_by_key(|x| x.0);
    let mut new = indices.to_vec();
    if indices.len() != free.len() + 2 * dum.len() {
        return Err(value_error("AssertionError"));
    }
    let mut namer = DummyNames::new(free.iter().map(|x| &x.0))?;
    let ctx = match indices.first() {
        Some(i) => i.context(),
        None => return Ok(new),
    };
    for &(p1, p2) in dum.iter() {
        let typ = index_type(&new[p1]).clone();
        let n = namer.next(&typ);
        new[p1] = super::new_index(&ctx, &n, &typ, true);
        new[p2] = super::new_index(&ctx, &n, &typ, false);
    }
    Ok(new)
}

/// `generate_indices_from_free_dum_index_types(free, dum, index_types)`.
pub fn generate_indices(
    free: &[(Expr, usize)],
    dum: &mut [(usize, usize)],
    index_types: &[Expr],
) -> Result<Vec<Expr>> {
    let n = free.len() + 2 * dum.len();
    let mut indices: Vec<Option<Expr>> = vec![None; n];
    for (idx, pos) in free {
        indices[*pos] = Some(idx.clone());
    }
    let mut namer = DummyNames::new(free.iter().map(|x| &x.0))?;
    for &(p1, p2) in dum.iter() {
        let typ = &index_types[p1];
        let n = namer.next(typ);
        let ctx = typ.context();
        indices[p1] = Some(super::new_index(&ctx, &n, typ, true));
        indices[p2] = Some(super::new_index(&ctx, &n, typ, false));
    }
    let indices: Vec<Expr> = indices
        .into_iter()
        .map(|x| x.ok_or_else(|| Error::Type("NoneType index".into())))
        .collect::<Result<_>>()?;
    replace_dummy_names(&indices, free, dum)
}

/// `components_canon_args(components)`: the tensor types of
/// `canonicalize`.
pub fn components_canon_args(components: &[Expr]) -> Result<Vec<TensorSpec>> {
    let mut numtyp: Vec<(Expr, usize)> = vec![];
    for t in components {
        match numtyp.last_mut() {
            Some((h, n)) if h == t => *n += 1,
            _ => numtyp.push((t.clone(), 1)),
        }
    }
    numtyp
        .into_iter()
        .map(|(h, n)| {
            let comm = super::head_comm(&h);
            let sym = if comm <= 1 {
                Some(comm as i64)
            } else {
                super::manager::get_comm(comm, comm)
            };
            let s = super::head_symmetry(&h);
            Ok(TensorSpec {
                base: super::symmetry::base(s)?,
                gens: super::symmetry::generators(s)?,
                n,
                sym,
            })
        })
        .collect()
}
