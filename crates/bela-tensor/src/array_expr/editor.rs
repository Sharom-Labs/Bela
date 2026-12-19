//! `_EditArrayContraction`: a contraction (or diagonal) of a tensor
//! product as an editable list of arguments, each with the contraction
//! group of each of its axes (`_ArgE`).
//!
//! An axis's entry is `None` when free, the number of its contraction
//! group otherwise, or `-1 - k` when it is on the `k`-th diagonal.
//! Arguments are identified as Python identifies the `_ArgE` objects: by
//! identity (here an id), not by value.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

use super::perm::invert;
use super::shape::{get_rank, usubranks};
use super::utils::{contraction_push_down, mapping_from_subranks};
use super::{ArrClass as A, is, value_error};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// An axis entry: free (`None`), contracted (`>= 0`) or diagonal (`< 0`).
pub type Ind = Option<i64>;

/// `_ArgE(element, indices)`.
#[derive(Clone, Debug)]
pub struct ArgE {
    pub id: usize,
    /// `None` once marked for removal.
    pub element: Option<Expr>,
    pub indices: Vec<Ind>,
}

impl ArgE {
    /// `_ArgE(element)`: all axes free.
    pub fn new(editor: &mut Editor, element: Expr) -> Result<ArgE> {
        let n = get_rank(&element)?.max(0) as usize;
        Ok(Self::with_indices(editor, element, vec![None; n]))
    }

    /// `_ArgE(element, indices)`.
    pub fn with_indices(editor: &mut Editor, element: Expr, indices: Vec<Ind>) -> ArgE {
        editor.next_id += 1;
        ArgE {
            id: editor.next_id,
            element: Some(element),
            indices,
        }
    }

    fn element(&self) -> Result<&Expr> {
        self.element
            .as_ref()
            .ok_or_else(|| Error::Type("cannot use a removed argument".into()))
    }
}

/// `_EditArrayContraction`.
#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub args_with_ind: Vec<ArgE>,
    pub number_of_contraction_indices: i64,
    /// `_track_permutation`: per argument the positions of its free axes,
    /// then the diagonal axes; `None` entries are dropped arguments.
    pub track_permutation: Option<Vec<Option<Vec<i64>>>>,
    next_id: usize,
}

impl Editor {
    /// `_EditArrayContraction(base_array)`.
    pub fn new(base: &Expr) -> Result<Editor> {
        let mut ed = Editor::default();
        type Parts = (Vec<(usize, usize)>, Expr, Vec<Vec<usize>>, Vec<Vec<usize>>);
        let (mapping, expr, groups, diagonalized): Parts = if is(base, A::ArrayContraction) {
            (
                mapping_from_subranks(&usubranks(base)?),
                base.args()[0].clone(),
                super::groups(base)?,
                vec![],
            )
        } else if is(base, A::ArrayDiagonal) {
            let inner = &base.args()[0];
            if is(inner, A::ArrayContraction) {
                let cgroups = super::groups(inner)?;
                let diag = super::groups(base)?
                    .iter()
                    .map(|g| contraction_push_down(&cgroups, g))
                    .collect::<Result<Vec<_>>>()?;
                (
                    mapping_from_subranks(&usubranks(inner)?),
                    inner.args()[0].clone(),
                    cgroups,
                    diag,
                )
            } else {
                (vec![], inner.clone(), vec![], super::groups(base)?)
            }
        } else if is(base, A::ArrayTensorProduct) {
            (vec![], base.clone(), vec![], vec![])
        } else {
            return Err(Error::NotImplemented(String::new()));
        };
        let args: Vec<Expr> = if is(&expr, A::ArrayTensorProduct) {
            expr.args().to_vec()
        } else {
            vec![expr]
        };
        for a in args {
            let arg = ArgE::new(&mut ed, a)?;
            ed.args_with_ind.push(arg);
        }
        for (i, g) in groups.iter().enumerate() {
            for &j in g {
                let (a, r) = *mapping.get(j).ok_or_else(|| Error::Key(j.to_string()))?;
                *ed.index_slot(a, r)? = Some(i as i64);
            }
        }
        ed.number_of_contraction_indices = groups.len() as i64;
        let mapping = mapping_from_subranks(&usubranks(base)?);
        for (i, g) in diagonalized.iter().enumerate() {
            for &j in g {
                let (a, r) = *mapping.get(j).ok_or_else(|| Error::Key(j.to_string()))?;
                *ed.index_slot(a, r)? = Some(-1 - i as i64);
            }
        }
        Ok(ed)
    }

    /// `args_with_ind[a].indices[r]`: a contraction whose subranks disagree
    /// with its arguments' (an elementwise function hiding a tensor
    /// product) has no such slot, an `IndexError` as in SymPy.
    fn index_slot(&mut self, a: usize, r: usize) -> Result<&mut Option<i64>> {
        self.args_with_ind
            .get_mut(a)
            .and_then(|arg| arg.indices.get_mut(r))
            .ok_or_else(|| Error::Index("list index out of range".into()))
    }

    /// An editor of the given arguments (for the bindings).
    pub fn from_parts(
        args: Vec<(Option<Expr>, Vec<Ind>)>,
        number_of_contraction_indices: i64,
        track_permutation: Option<Vec<Option<Vec<i64>>>>,
    ) -> Editor {
        let mut ed = Editor {
            number_of_contraction_indices,
            track_permutation,
            ..Editor::default()
        };
        for (element, indices) in args {
            ed.next_id += 1;
            ed.args_with_ind.push(ArgE {
                id: ed.next_id,
                element,
                indices,
            });
        }
        ed
    }

    /// The position of the argument `id` (`args_with_ind.index(arg)`).
    pub fn index_of(&self, id: usize) -> Result<usize> {
        self.args_with_ind
            .iter()
            .position(|a| a.id == id)
            .ok_or_else(|| value_error("_ArgE is not in list"))
    }

    /// `insert_after(arg, new_arg)`.
    pub fn insert_after(&mut self, id: usize, new: ArgE) -> Result<()> {
        let pos = self.index_of(id)?;
        self.args_with_ind.insert(pos + 1, new);
        Ok(())
    }

    /// `get_new_contraction_index()`.
    pub fn get_new_contraction_index(&mut self) -> i64 {
        self.number_of_contraction_indices += 1;
        self.number_of_contraction_indices - 1
    }

    /// `refresh_indices()`: the groups renumbered from zero.
    pub fn refresh_indices(&mut self) {
        let mut seen: Vec<i64> = vec![];
        for a in &self.args_with_ind {
            for i in a.indices.iter().flatten() {
                if !seen.contains(i) {
                    seen.push(*i);
                }
            }
        }
        let mut sorted = seen.clone();
        sorted.sort_unstable();
        let map: HashMap<i64, i64> = sorted
            .iter()
            .enumerate()
            .map(|(i, &e)| (e, i as i64))
            .collect();
        self.number_of_contraction_indices = map.len() as i64;
        for a in &mut self.args_with_ind {
            a.indices = a.indices.iter().map(|i| i.map(|i| map[&i])).collect();
        }
    }

    /// `merge_scalars()`: the arguments of rank zero multiplied into the
    /// first one.
    pub fn merge_scalars(&mut self) -> Result<()> {
        let mut scalars = vec![];
        let mut rest = vec![];
        for a in std::mem::take(&mut self.args_with_ind) {
            if a.indices.is_empty() {
                scalars.push(a);
            } else {
                rest.push(a);
            }
        }
        self.args_with_ind = rest;
        let factors = scalars
            .iter()
            .map(|a| {
                let element = a.element()?.clone();
                if is(&element, A::ArrayElementwiseApplyFunc)
                    && get_rank(&element)? == 0
                    && let Some(converted) = super::to_matrix::array2matrix(&element)?
                    && super::shape::shape_attr(&converted)?.is_none()
                {
                    return Ok(converted);
                }
                Ok(element)
            })
            .collect::<Result<Vec<_>>>()?;
        let ctx = match factors
            .first()
            .or_else(|| self.args_with_ind.first().and_then(|a| a.element.as_ref()))
        {
            Some(e) => e.context(),
            None => return Ok(()),
        };
        let scalar = ctx.mul(factors)?;
        if self.args_with_ind.is_empty() {
            let a = ArgE::new(self, scalar)?;
            self.args_with_ind.push(a);
        } else {
            let first = self.args_with_ind[0].element()?.clone();
            self.args_with_ind[0].element = Some(super::to_matrix::a2m_tensor_product(
                &ctx,
                vec![scalar, first],
            )?);
        }
        Ok(())
    }

    /// `to_array_contraction()`: the expression the editor holds.
    pub fn to_array_contraction(&mut self) -> Result<Expr> {
        let mut freq: HashMap<Ind, usize> = HashMap::new();
        for a in &self.args_with_ind {
            for i in &a.indices {
                *freq.entry(*i).or_default() += 1;
            }
        }
        let free_count = *freq.get(&None).unwrap_or(&0) as i64;
        let mut counter = 0usize;
        let mut diag: Vec<(i64, Vec<usize>)> = vec![];
        let mut inv1: Vec<i64> = vec![];
        let mut inv2: Vec<i64> = vec![];
        let mut done: Vec<i64> = vec![];
        let mut counter4 = 0i64;
        for a in &mut self.args_with_ind {
            let mut counter2 = 0usize;
            for ind in &a.indices {
                let Some(i) = *ind else {
                    inv1.push(counter4);
                    counter2 += 1;
                    counter4 += 1;
                    continue;
                };
                if i >= 0 {
                    continue;
                }
                let key = -1 - i;
                match diag.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, v)) => v.push(counter + counter2),
                    None => diag.push((key, vec![counter + counter2])),
                }
                if freq[&Some(i)] == 1 && !done.contains(&i) {
                    inv1.push(free_count - 1 - i);
                    done.push(i);
                } else if !done.contains(&i) {
                    inv2.push(free_count - 1 - i);
                    done.push(i);
                }
                counter2 += 1;
            }
            a.indices = a.indices.iter().map(|i| i.filter(|&i| i >= 0)).collect();
            counter += a.indices.iter().filter(|i| i.is_none()).count();
        }
        inv1.extend(inv2);
        let p = py_invert(&inv1)?;
        let diag_groups: Vec<Vec<usize>> = diag
            .into_iter()
            .map(|(_, v)| v)
            .filter(|v| v.len() > 1)
            .collect();
        self.merge_scalars()?;
        self.refresh_indices();
        let args = self
            .args_with_ind
            .iter()
            .map(|a| a.element().cloned())
            .collect::<Result<Vec<_>>>()?;
        let Some(first) = args.first() else {
            return Err(Error::Index("list index out of range".into()));
        };
        let ctx = first.context();
        let groups = self.get_contraction_indices()?;
        let tp = super::product::tensor_product(&ctx, args)?;
        let c = super::contraction::contraction(&ctx, &tp, groups)?;
        let mut expr2 = super::diagonal::diagonal(&ctx, &c, diag_groups, false)?;
        if let Some(track) = &self.track_permutation {
            let flat: Vec<i64> = track.iter().flatten().flatten().copied().collect();
            let p2 = py_invert(&flat)?;
            expr2 = super::permute::permute_dims(&ctx, &expr2, &p2)?;
        }
        super::permute::permute_dims(&ctx, &expr2, &p)
    }

    /// `get_contraction_indices()`: the positions of the axes of each group.
    pub fn get_contraction_indices(&self) -> Result<Vec<Vec<usize>>> {
        let n = self.number_of_contraction_indices.max(0) as usize;
        let mut out: Vec<Vec<usize>> = vec![vec![]; n];
        let mut pos = 0;
        for a in &self.args_with_ind {
            for j in &a.indices {
                if let Some(j) = j {
                    let k = py_index(*j, n)?;
                    out[k].push(pos);
                }
                pos += 1;
            }
        }
        Ok(out)
    }

    /// `get_mapping_for_index(ind)`: `(argument, axis)` of the axes in the
    /// group.
    pub fn get_mapping_for_index(&self, ind: i64) -> Result<Vec<(usize, usize)>> {
        if ind >= self.number_of_contraction_indices {
            return Err(value_error("index value exceeding the index range"));
        }
        let mut out = vec![];
        for (i, a) in self.args_with_ind.iter().enumerate() {
            for (j, x) in a.indices.iter().enumerate() {
                if *x == Some(ind) {
                    out.push((i, j));
                }
            }
        }
        Ok(out)
    }

    /// `get_contraction_indices_to_ind_rel_pos()`.
    pub fn get_contraction_indices_to_ind_rel_pos(&self) -> Result<Vec<Vec<(usize, usize)>>> {
        let n = self.number_of_contraction_indices.max(0) as usize;
        let mut out: Vec<Vec<(usize, usize)>> = vec![vec![]; n];
        for (i, a) in self.args_with_ind.iter().enumerate() {
            for (j, x) in a.indices.iter().enumerate() {
                if let Some(x) = x {
                    out[py_index(*x, n)?].push((i, j));
                }
            }
        }
        Ok(out)
    }

    /// `count_args_with_index(index)`.
    pub fn count_args_with_index(&self, index: Ind) -> usize {
        self.args_with_ind
            .iter()
            .filter(|a| a.indices.contains(&index))
            .count()
    }

    /// `get_args_with_index(index)`: the ids of the arguments.
    pub fn get_args_with_index(&self, index: Ind) -> Vec<usize> {
        self.args_with_ind
            .iter()
            .filter(|a| a.indices.contains(&index))
            .map(|a| a.id)
            .collect()
    }

    /// `number_of_diagonal_indices`.
    pub fn number_of_diagonal_indices(&self) -> usize {
        let mut seen: Vec<i64> = vec![];
        for a in &self.args_with_ind {
            for i in a.indices.iter().flatten() {
                if *i < 0 && !seen.contains(i) {
                    seen.push(*i);
                }
            }
        }
        seen.len()
    }

    /// `track_permutation_start()`.
    pub fn track_permutation_start(&mut self) {
        let mut perm: Vec<Option<Vec<i64>>> = vec![];
        let mut diag: Vec<i64> = vec![];
        let mut counter = 0;
        let mut counter2 = -1;
        for a in &self.args_with_ind {
            let mut p = vec![];
            for i in &a.indices {
                if let Some(i) = i {
                    if *i < 0 {
                        diag.push(counter2);
                        counter2 -= 1;
                    }
                    continue;
                }
                p.push(counter);
                counter += 1;
            }
            perm.push(Some(p));
        }
        let max_ind = perm
            .iter()
            .flatten()
            .map(|p| p.iter().copied().max().unwrap_or(-1))
            .max()
            .unwrap_or(-1);
        perm.push(Some(diag.iter().map(|i| max_ind - i).collect()));
        self.track_permutation = Some(perm);
    }

    /// `track_permutation_merge(destination, from_element)`.
    pub fn track_permutation_merge(&mut self, dest: usize, from: usize) -> Result<()> {
        let d = self.index_of(dest)?;
        let f = self.index_of(from)?;
        let track = self
            .track_permutation
            .as_mut()
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let moved = track[f].clone().unwrap_or_default();
        if let Some(t) = track[d].as_mut() {
            t.extend(moved);
        }
        track.remove(f);
        Ok(())
    }

    /// `get_absolute_free_range(arg)`.
    pub fn get_absolute_free_range(&self, id: usize) -> Result<(usize, usize)> {
        let mut counter = 0;
        for a in &self.args_with_ind {
            let n = a.indices.iter().filter(|i| i.is_none()).count();
            if a.id == id {
                return Ok((counter, counter + n));
            }
            counter += n;
        }
        Err(Error::Index("argument not found".into()))
    }

    /// `get_absolute_range(arg)`.
    pub fn get_absolute_range(&self, id: usize) -> Result<(usize, usize)> {
        let mut counter = 0;
        for a in &self.args_with_ind {
            let n = a.indices.len();
            if a.id == id {
                return Ok((counter, counter + n));
            }
            counter += n;
        }
        Err(Error::Index("argument not found".into()))
    }

    /// The position of the argument `id` among the arguments, and the
    /// argument.
    pub fn arg(&self, id: usize) -> Result<&ArgE> {
        Ok(&self.args_with_ind[self.index_of(id)?])
    }

    /// The argument `id`, mutable.
    pub fn arg_mut(&mut self, id: usize) -> Result<&mut ArgE> {
        let i = self.index_of(id)?;
        Ok(&mut self.args_with_ind[i])
    }
}

/// Python's `l[i]` index of a list of length `n` (negative from the end).
fn py_index(i: i64, n: usize) -> Result<usize> {
    let k = if i < 0 { i + n as i64 } else { i };
    if k < 0 || k >= n as i64 {
        return Err(Error::Index("list index out of range".into()));
    }
    Ok(k as usize)
}

/// `_af_invert(a)` of a list that need not be a permutation, failing as
/// Python does (`IndexError`) when it can't be inverted.
pub fn py_invert(a: &[i64]) -> Result<Vec<usize>> {
    let n = a.len();
    let mut inv = vec![0; n];
    for (i, &ai) in a.iter().enumerate() {
        inv[py_index(ai, n)?] = i;
    }
    Ok(inv)
}

/// `_af_invert` of a permutation in array form.
pub fn invert_af(a: &[usize]) -> Vec<usize> {
    invert(a)
}
