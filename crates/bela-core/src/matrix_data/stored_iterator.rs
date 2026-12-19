//! Retained sparse backing views for RepMatrix nonzero iterators.
//!
//! Integer-key combined-dictionary cursor/compaction behavior follows CPython
//! 3.14 Objects/dictobject.c (Python Software Foundation license). This is a
//! native storage model, not an embedded Python runtime or hash-table binding.
use super::{EntryLayout, Matrix, stored};
use crate::{Error, Expr, Result};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug)]
struct Ordered<V> {
    slots: Vec<Option<(usize, V)>>,
    positions: HashMap<usize, usize>,
    capacity: usize,
}
impl<V: Clone> Ordered<V> {
    fn new() -> Self {
        Self {
            slots: vec![],
            positions: HashMap::new(),
            capacity: 5,
        }
    }
    // Bulk-load a fresh dictionary. There are no deleted slots and keys
    // arrive once, so we only need the logical capacity normal inserts
    // would reach (physical allocation does not affect its cursor rules).
    fn from_unique(entries: impl Iterator<Item = (usize, V)>) -> Self {
        let (min, max) = entries.size_hint();
        let reserve = max.unwrap_or(min);
        let mut slots = Vec::with_capacity(reserve);
        let mut positions = HashMap::with_capacity(reserve);
        for (key, value) in entries {
            let previous = positions.insert(key, slots.len());
            debug_assert!(previous.is_none());
            slots.push(Some((key, value)));
        }
        let mut capacity = 5;
        while capacity < slots.len() {
            capacity = Self::insertion_capacity(capacity);
        }
        Self {
            slots,
            positions,
            capacity,
        }
    }
    fn insertion_capacity(len: usize) -> usize {
        let size = len.saturating_mul(3).max(8).next_power_of_two();
        size / 3 * 2 + (size % 3) * 2 / 3
    }
    fn get(&self, key: usize) -> Option<&V> {
        self.positions
            .get(&key)
            .and_then(|i| self.slots[*i].as_ref())
            .map(|(_, v)| v)
    }
    fn insert(&mut self, key: usize, value: V) {
        if let Some(i) = self.positions.get(&key) {
            self.slots[*i] = Some((key, value));
            return;
        }
        if self.slots.len() == self.capacity {
            self.capacity = Self::insertion_capacity(self.positions.len());
            self.slots.retain(Option::is_some);
            self.positions.clear();
            for (i, item) in self.slots.iter().enumerate() {
                self.positions.insert(item.as_ref().unwrap().0, i);
            }
        }
        self.positions.insert(key, self.slots.len());
        self.slots.push(Some((key, value)));
    }
    fn remove(&mut self, key: usize) {
        if let Some(i) = self.positions.remove(&key) {
            self.slots[i] = None;
        }
    }
    fn len(&self) -> usize {
        self.positions.len()
    }
    fn copied(&self) -> Self {
        if self.len() != 0 && self.len() >= self.slots.len() * 2 / 3 {
            return Self {
                slots: self.slots.clone(),
                positions: self.positions.clone(),
                capacity: self.capacity,
            };
        }
        let mut result = Self::new();
        for (key, value) in self.slots.iter().flatten() {
            result.insert(*key, value.clone());
        }
        result
    }
}
#[derive(Clone, Debug)]
struct Cursor {
    position: usize,
    remaining: usize,
    expected: usize,
}
impl Cursor {
    fn new<V: Clone>(dict: &Ordered<V>) -> Self {
        Self {
            position: 0,
            remaining: dict.len(),
            expected: dict.len(),
        }
    }
    fn next<V: Clone>(&mut self, dict: &Ordered<V>) -> Result<Option<(usize, V)>> {
        if self.expected != dict.len() {
            return Err(Error::Runtime(
                "dictionary changed size during iteration".into(),
            ));
        }
        while let Some(item) = dict.slots.get(self.position) {
            self.position += 1;
            if let Some((key, value)) = item {
                if self.remaining == 0 {
                    return Err(Error::Runtime(
                        "dictionary keys changed during iteration".into(),
                    ));
                }
                self.remaining -= 1;
                return Ok(Some((*key, value.clone())));
            }
        }
        Ok(None)
    }
}
type Row = Arc<Mutex<Ordered<(bool, Expr)>>>;
/// Coordinates, symbolic-Integer key flags (row, column), and cell image.
pub type TypedStoredItem = ((usize, usize), (bool, bool), Expr);
/// A domain representation is replaced, not edited, by domain conversion,
/// fill and shape changes. Existing iterators keep this allocation alive.
#[derive(Debug)]
pub struct StoredRepresentation {
    rows: Ordered<(bool, Row)>,
}
impl StoredRepresentation {
    pub fn new(matrix: &Matrix, layout: &EntryLayout) -> Self {
        let rows = Ordered::from_unique(layout.stored_rows().iter().filter_map(|(i, cols)| {
            let mut first_key_kind = None;
            let row = Ordered::from_unique(cols.iter().filter_map(|&j| {
                let value = matrix.get(*i, j);
                if !stored(value) {
                    return None;
                }
                let (row_kind, col_kind) = layout.key_kind(*i, j);
                first_key_kind.get_or_insert(row_kind);
                Some((j, (col_kind, value.clone())))
            }));
            first_key_kind.map(|kind| (*i, (kind, Arc::new(Mutex::new(row)))))
        }));
        Self { rows }
    }
    pub fn copied(&self) -> Self {
        let mut result = Self {
            rows: Ordered::new(),
        };
        for (i, (kind, row)) in self.rows.slots.iter().flatten() {
            let row = row
                .lock()
                .expect("native row copying does not run host code")
                .copied();
            result.rows.insert(*i, (*kind, Arc::new(Mutex::new(row))));
        }
        result
    }
    pub fn set(&mut self, i: usize, j: usize, value: Expr) {
        self.set_typed(i, j, value, (false, false));
    }
    pub fn set_typed(&mut self, i: usize, j: usize, value: Expr, kind: (bool, bool)) {
        if stored(&value) {
            let row = match self.rows.get(i) {
                Some((_, row)) => row.clone(),
                None => {
                    let row = Arc::new(Mutex::new(Ordered::new()));
                    self.rows.insert(i, (kind.0, row.clone()));
                    row
                }
            };
            let mut row = row
                .lock()
                .expect("native row mutation does not run host code");
            let col_kind = row.get(j).map_or(kind.1, |cell| cell.0);
            row.insert(j, (col_kind, value));
        } else if let Some((_, row)) = self.rows.get(i).cloned() {
            let mut row = row
                .lock()
                .expect("native row mutation does not run host code");
            row.remove(j);
            if row.len() == 0 {
                self.rows.remove(i);
            }
        }
    }
}
/// Generator state: outer iteration starts at first next(), and each inner
/// row iterator begins only when that row is reached. Captured rows survive
/// removal/reinsertion of their outer key.
#[derive(Clone, Debug)]
pub struct StoredIterator {
    source: Option<Arc<Mutex<StoredRepresentation>>>,
    outer: Option<Cursor>,
    row: Option<(usize, bool, Row, Cursor)>,
    done: bool,
}
impl StoredIterator {
    pub fn new(source: Arc<Mutex<StoredRepresentation>>) -> Self {
        Self {
            source: Some(source),
            outer: None,
            row: None,
            done: false,
        }
    }
    pub fn next_item(&mut self) -> Result<Option<((usize, usize), Expr)>> {
        self.next_typed_item()
            .map(|v| v.map(|(key, _, value)| (key, value)))
    }
    /// Advance while retaining builtin versus symbolic dictionary-key types.
    pub fn next_typed_item(&mut self) -> Result<Option<TypedStoredItem>> {
        if self.done {
            return Ok(None);
        }
        let result = self.advance();
        if !matches!(result, Ok(Some(_))) {
            self.done = true;
            self.row = None;
            self.source = None;
        }
        result
    }
    fn advance(&mut self) -> Result<Option<TypedStoredItem>> {
        loop {
            if let Some((i, row_kind, row, cursor)) = &mut self.row {
                let row = row
                    .lock()
                    .map_err(|_| Error::Runtime("native row is poisoned".into()))?;
                if let Some((j, (col_kind, value))) = cursor.next(&row)? {
                    return Ok(Some(((*i, j), (*row_kind, col_kind), value)));
                }
            }
            self.row = None;
            let source = self
                .source
                .as_ref()
                .expect("active iterator representation")
                .lock()
                .map_err(|_| Error::Runtime("native representation is poisoned".into()))?;
            let cursor = self.outer.get_or_insert_with(|| Cursor::new(&source.rows));
            let Some((i, (row_kind, row))) = cursor.next(&source.rows)? else {
                return Ok(None);
            };
            let cursor = Cursor::new(
                &*row
                    .lock()
                    .map_err(|_| Error::Runtime("native row is poisoned".into()))?,
            );
            self.row = Some((i, row_kind, row, cursor));
        }
    }
}

#[cfg(test)]
#[path = "stored_iterator/tests.rs"]
mod tests;
