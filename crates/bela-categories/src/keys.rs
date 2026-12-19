//! `default_sort_key` of the Python lists SymPy's layout code sorts.

use crate::Expr;
use crate::order::{Key, sort_key};

/// `default_sort_key(list)`, as far as comparing it with the key of another
/// list goes: by length, then item by item.
pub(crate) fn list_key(items: &[Expr]) -> Key {
    let keys: Vec<Key> = items.iter().map(sort_key).collect();
    Key::Tuple(vec![Key::Int(items.len() as i64), Key::Tuple(keys.into())].into())
}

/// `sorted(items, key=default_sort_key)`.
pub(crate) fn sorted(items: impl IntoIterator<Item = Expr>) -> Vec<Expr> {
    let mut v: Vec<Expr> = items.into_iter().collect();
    v.sort_by_cached_key(sort_key);
    v
}
