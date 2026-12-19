//! Observable domain and insertion order of an explicit matrix's sparse backing.
//! Values are still held by Matrix; this metadata is independent of bindings.
use super::{Matrix, stored};
use crate::{Expr, Number};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryDomain {
    Integer,
    Rational,
    Expression,
}
impl EntryDomain {
    pub(super) fn of(value: &Expr) -> Self {
        match value.as_number() {
            Some(Number::Integer(_)) => Self::Integer,
            Some(Number::Rational(_)) => Self::Rational,
            _ => Self::Expression,
        }
    }
    pub fn for_matrix(matrix: &Matrix) -> Self {
        matrix
            .data
            .iter()
            .map(Self::of)
            .max()
            .unwrap_or(Self::Integer)
    }
    pub fn iterator_name(self) -> &'static str {
        if self == Self::Expression {
            "generator"
        } else {
            "map"
        }
    }
}
#[derive(Clone, Debug)]
pub struct EntryLayout {
    pub domain: EntryDomain,
    rows: Vec<(usize, Vec<usize>)>,
    key_kinds: std::collections::HashMap<(usize, usize), (bool, bool)>,
}
impl EntryLayout {
    pub fn new(matrix: &Matrix) -> Self {
        let mut result = Self {
            domain: EntryDomain::for_matrix(matrix),
            rows: vec![],
            key_kinds: Default::default(),
        };
        for ((i, j), _) in matrix.stored_items() {
            if let Some((row, cols)) = result.rows.last_mut()
                && *row == i
            {
                cols.push(j);
            } else {
                result.rows.push((i, vec![j]));
            }
        }
        result
    }
    /// True flags identify symbolic Integer dictionary keys, not builtin ints.
    pub fn key_kind(&self, i: usize, j: usize) -> (bool, bool) {
        self.key_kinds.get(&(i, j)).copied().unwrap_or_default()
    }
    /// Sparse callback construction receives symbolic Integer coordinates.
    pub fn symbolic_keys(&mut self) {
        for (i, cols) in &self.rows {
            for j in cols {
                self.key_kinds.insert((*i, *j), (true, true));
            }
        }
    }
    fn insert(&mut self, i: usize, j: usize) {
        if let Some((_, cols)) = self.rows.iter_mut().find(|(row, _)| *row == i) {
            cols.push(j);
        } else {
            self.rows.push((i, vec![j]));
        }
    }
    pub fn set(&mut self, matrix: &mut Matrix, i: usize, j: usize, value: Expr) {
        self.domain = self.domain.max(EntryDomain::of(&value));
        let value = if value.as_number().is_some_and(Number::is_zero)
            || matches!(value.node(), crate::Node::Special(crate::Special::False))
        {
            value.context().zero()
        } else {
            value
        };
        let old = stored(matrix.get(i, j));
        let new = stored(&value);
        if old && !new {
            self.key_kinds.remove(&(i, j));
            let row = self
                .rows
                .iter()
                .position(|(row, _)| *row == i)
                .expect("stored row");
            self.rows[row].1.retain(|col| *col != j);
            if self.rows[row].1.is_empty() {
                self.rows.remove(row);
            }
        } else if !old && new {
            let symbolic_row = self
                .rows
                .iter()
                .find(|(row, _)| *row == i)
                .and_then(|(_, cols)| cols.first())
                .is_some_and(|col| self.key_kind(i, *col).0);
            if symbolic_row {
                self.key_kinds.insert((i, j), (true, false));
            }
            self.insert(i, j);
        }
        matrix.set(i, j, value);
    }
    pub(super) fn stored_rows(&self) -> &[(usize, Vec<usize>)] {
        &self.rows
    }

    pub fn items<'a>(
        &'a self,
        matrix: &'a Matrix,
    ) -> impl Iterator<Item = ((usize, usize), &'a Expr)> {
        self.rows
            .iter()
            .flat_map(move |(i, cols)| cols.iter().map(move |j| ((*i, *j), matrix.get(*i, *j))))
    }
    pub fn fill(&mut self, matrix: &mut Matrix, value: Expr) {
        matrix.fill(value);
        *self = Self::new(matrix);
        // MutableRepMatrix.fill always creates an EXRAW representation.
        self.domain = EntryDomain::Expression;
    }
    /// Preserve source dictionary order while dropping entries removed by a
    /// scalar map. A nonzero zero image creates fresh row-major storage.
    /// Some maps infer a fresh output domain.
    pub fn mapped(&self, matrix: &Matrix, preserve_domain: bool) -> Self {
        let mut old = vec![false; matrix.data.len()];
        for (i, cols) in &self.rows {
            for j in cols {
                old[i * matrix.cols + j] = true;
            }
        }
        if matrix
            .stored_items()
            .any(|((i, j), _)| !old[i * matrix.cols + j])
        {
            return Self::new(matrix);
        }
        let mut result = self.clone();
        for (i, cols) in &mut result.rows {
            cols.retain(|j| stored(matrix.get(*i, *j)));
        }
        result.rows.retain(|(_, cols)| !cols.is_empty());
        result
            .key_kinds
            .retain(|(i, j), _| stored(matrix.get(*i, *j)));
        if !preserve_domain {
            result.domain = Self::new(matrix).domain;
        }
        result
    }
    /// DOK reshaping preserves source encounter order while regrouping rows.
    /// Arithmetic involving any symbolic coordinate or column count creates
    /// symbolic Integer keys for both resulting coordinates.
    pub fn reshaped(&self, source: &Matrix, result: &Matrix, symbolic_cols: bool) -> Self {
        let mut layout = Self::new(result);
        layout.rows.clear();
        for ((i, j), _) in self.items(source) {
            let flat = i * source.cols + j;
            let key = (flat / result.cols, flat % result.cols);
            layout.insert(key.0, key.1);
            let (row, col) = self.key_kind(i, j);
            if symbolic_cols || row || col {
                layout.key_kinds.insert(key, (true, true));
            }
        }
        layout
    }
    /// Domain and SDM extraction order, including repeated/reordered axes.
    /// The source intersects selected-index sets with dictionary keys before
    /// emitting each source row/column's output positions.
    pub fn extracted(&self, rows: &[usize], cols: &[usize]) -> Self {
        use std::collections::HashMap;
        if rows.is_empty() || cols.is_empty() || self.rows.is_empty() {
            return Self {
                domain: self.domain,
                rows: vec![],
                key_kinds: Default::default(),
            };
        }
        let positions = |indices: &[usize]| {
            let mut map = HashMap::<usize, Vec<usize>>::new();
            for (output, input) in indices.iter().copied().enumerate() {
                map.entry(input).or_default().push(output);
            }
            map
        };
        fn intersection(selected: &[usize], keys: &[usize]) -> Vec<usize> {
            let hash = |n: &usize| *n as u64;
            let set = crate::python_hash::py_set_order_by(selected.iter().copied(), hash);
            // CPython dict-view intersection iterates the keys on ties.
            let selected_keys = set
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            let stored_keys = keys
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            let values = if keys.len() <= set.len() {
                keys.iter()
                    .filter(|n| selected_keys.contains(n))
                    .copied()
                    .collect::<Vec<_>>()
            } else {
                set.into_iter()
                    .filter(|n| stored_keys.contains(n))
                    .collect()
            };
            crate::python_hash::py_set_order_by(values, hash)
        }
        let (rowmap, colmap) = (positions(rows), positions(cols));
        let rowkeys = self.rows.iter().map(|(i, _)| *i).collect::<Vec<_>>();
        let source_rows = self
            .rows
            .iter()
            .map(|(i, cols)| (*i, cols))
            .collect::<HashMap<_, _>>();
        let mut result = Self {
            domain: self.domain,
            rows: vec![],
            key_kinds: Default::default(),
        };
        for i in intersection(rows, &rowkeys) {
            let source_cols = source_rows[&i];
            let output_cols = intersection(cols, source_cols)
                .into_iter()
                .flat_map(|j| colmap[&j].iter().copied())
                .collect::<Vec<_>>();
            if !output_cols.is_empty() {
                for output_row in &rowmap[&i] {
                    result.rows.push((*output_row, output_cols.clone()));
                }
            }
        }
        result
    }
    pub fn transpose(&self) -> Self {
        let mut result = Self {
            domain: self.domain,
            rows: vec![],
            key_kinds: Default::default(),
        };
        let mut positions = std::collections::HashMap::new();
        for (i, cols) in &self.rows {
            for j in cols {
                let next = result.rows.len();
                let position = *positions.entry(*j).or_insert(next);
                if position == next {
                    result.rows.push((*j, vec![]));
                }
                let (old_row, old_col) = self.key_kind(*i, *j);
                let row_kind = result.rows[position]
                    .1
                    .first()
                    .map_or(old_col, |col| result.key_kind(*j, *col).0);
                if row_kind || old_row {
                    result.key_kinds.insert((*j, *i), (row_kind, old_row));
                }
                result.rows[position].1.push(*i);
            }
        }
        result
    }
    pub fn delete(&mut self, index: usize, row: bool) {
        // DomainMatrix deletion concatenates two extract_slice results.
        // Slicing recreates builtin integer coordinate keys.
        let mut first = vec![];
        let mut second = vec![];
        if row {
            for (i, cols) in &self.rows {
                if *i < index {
                    first.push((*i, cols.clone()));
                } else if *i > index {
                    second.push((*i - 1, cols.clone()));
                }
            }
            first.extend(second);
        } else {
            for (i, cols) in &self.rows {
                let left = cols
                    .iter()
                    .copied()
                    .filter(|j| *j < index)
                    .collect::<Vec<_>>();
                if !left.is_empty() {
                    first.push((*i, left));
                }
            }
            for (i, cols) in &self.rows {
                let right = cols
                    .iter()
                    .copied()
                    .filter(|j| *j > index)
                    .map(|j| j - 1)
                    .collect::<Vec<_>>();
                if right.is_empty() {
                    continue;
                }
                if let Some((_, cols)) = first.iter_mut().find(|(row, _)| row == i) {
                    cols.extend(right);
                } else {
                    first.push((*i, right));
                }
            }
        }
        self.rows = first;
        self.key_kinds.clear();
    }
    pub fn swap(&mut self, matrix: &mut Matrix, i: usize, j: usize, row: bool) {
        let count = if row { matrix.cols } else { matrix.rows };
        for k in 0..count {
            let (a, b) = if row {
                ((i, k), (j, k))
            } else {
                ((k, i), (k, j))
            };
            let left = matrix.get(a.0, a.1).clone();
            let right = matrix.get(b.0, b.1).clone();
            self.set(matrix, a.0, a.1, right);
            self.set(matrix, b.0, b.1, left);
        }
    }
}

#[cfg(test)]
#[path = "entry_layout/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "entry_layout/reshape_tests.rs"]
mod reshape_tests;
