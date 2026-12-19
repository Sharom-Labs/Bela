//! CPython-compatible structural hashing and immutable table replay.

mod atomic_hash;
mod numeric;
mod structural_hash;
pub(crate) use atomic_hash::clear_string_hashes;
pub(crate) use atomic_hash::{fixed_seed, replace_fixed_seed};
pub use atomic_hash::{
    fixed_seed_bytes_hash, fixed_seed_str_hash, host_string_hash_installed, install_string_hash,
    with_fixed_string_hash,
};
pub use atomic_hash::{string as str_hash, tuple as tuple_hash};
pub use numeric::numeric_hash;
pub use structural_hash::{HashMemo, structural_hash, structural_hash_fixed, structural_hash_with};

/// The current host's string hash, or CPython's seed-zero hash natively.
pub fn string_hash(value: &str) -> i64 {
    with_fixed_string_hash(|| str_hash(value).expect("string hash service") as i64)
}

/// CPython's tuple hash of already-hashed items.
pub fn tuple_hash_values(values: impl IntoIterator<Item = i64>) -> i64 {
    tuple_hash(values.into_iter().map(|h| h as u64)) as i64
}

const LINEAR_PROBES: usize = 9;
const PERTURB_SHIFT: u32 = 5;

/// `set_insert_clean`: place `v` in a table known not to contain it.
fn insert_clean<T>(table: &mut [Option<T>], v: T, hash: &impl Fn(&T) -> u64) {
    let mask = table.len() - 1;
    let mut perturb = hash(&v);
    let mut i = (perturb as usize) & mask;
    loop {
        if table[i].is_none() {
            table[i] = Some(v);
            return;
        }
        if i + LINEAR_PROBES <= mask {
            for j in 1..=LINEAR_PROBES {
                if table[i + j].is_none() {
                    table[i + j] = Some(v);
                    return;
                }
            }
        }
        perturb >>= PERTURB_SHIFT;
        i = (i
            .wrapping_mul(5)
            .wrapping_add(1)
            .wrapping_add(perturb as usize))
            & mask;
    }
}

/// `list(set(values))` for expressions added in order, by their SymPy
/// hashes; the given order when an element has no known hash.
pub fn expr_set_order(values: Vec<crate::Expr>) -> Vec<crate::Expr> {
    let Some(hashed) = values
        .iter()
        .map(|e| structural_hash(e).map(|h| (e.clone(), h)))
        .collect::<Option<Vec<_>>>()
    else {
        return values;
    };
    py_set_order_by(hashed, |(_, h)| *h)
        .into_iter()
        .map(|(e, _)| e)
        .collect()
}

/// The same set-table traversal for values with known Python hashes.
pub fn py_set_order_by<T: Clone + PartialEq>(
    values: impl IntoIterator<Item = T>,
    hash: impl Fn(&T) -> u64,
) -> Vec<T> {
    build_table(values, &hash).into_iter().flatten().collect()
}

fn build_table<T: Clone + PartialEq>(
    values: impl IntoIterator<Item = T>,
    hash: &impl Fn(&T) -> u64,
) -> Vec<Option<T>> {
    let mut table: Vec<Option<T>> = vec![None; 8];
    let (mut fill, mut used) = (0usize, 0usize);
    for v in values {
        let mask = table.len() - 1;
        let mut perturb = hash(&v);
        let mut i = (perturb as usize) & mask;
        let slot = 'probe: loop {
            let mut probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            let mut k = i;
            loop {
                match &table[k] {
                    None => break 'probe Some(k),
                    Some(x) if *x == v => break 'probe None,
                    _ => {}
                }
                if probes == 0 {
                    break;
                }
                probes -= 1;
                k += 1;
            }
            perturb >>= PERTURB_SHIFT;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize))
                & mask;
        };
        let Some(k) = slot else { continue };
        table[k] = Some(v);
        fill += 1;
        used += 1;
        if fill * 5 >= mask * 3 {
            let minused = if used > 50000 { used * 2 } else { used * 4 };
            let mut size = 8;
            while size <= minused {
                size <<= 1;
            }
            let old = std::mem::replace(&mut table, vec![None; size]);
            for x in old.into_iter().flatten() {
                insert_clean(&mut table, x, &hash);
            }
        }
    }
    table
}

/// Table traversal after `set(values).update(set(extra))`. CPython merges
/// sets differently from adding the concatenated input, including its resize
/// threshold and the empty-destination table-copy fast path.
pub fn py_set_union_order_by<T: Clone + PartialEq>(
    values: impl IntoIterator<Item = T>,
    extra: impl IntoIterator<Item = T>,
    hash: impl Fn(&T) -> u64,
) -> Vec<T> {
    let mut table = build_table(values, &hash);
    let other = build_table(extra, &hash);
    union_table(&mut table, other, &hash);
    table.into_iter().flatten().collect()
}

fn union_table<T: Clone + PartialEq>(
    table: &mut Vec<Option<T>>,
    other: Vec<Option<T>>,
    hash: &impl Fn(&T) -> u64,
) {
    let mut used = table.iter().flatten().count();
    let other_used = other.iter().flatten().count();
    if other_used == 0 {
        return;
    }
    if (used + other_used) * 5 >= (table.len() - 1) * 3 {
        let minused = (used + other_used) * 2;
        let mut size = 8;
        while size <= minused {
            size <<= 1;
        }
        let old = std::mem::replace(table, vec![None; size]);
        for value in old.into_iter().flatten() {
            insert_clean(table, value, hash);
        }
    }
    if used == 0 && table.len() == other.len() {
        *table = other;
        return;
    }
    // With no deletions there are no dummy slots. Check duplicates before
    // using the clean insertion probe on the existing destination table.
    for value in other.into_iter().flatten() {
        if table.iter().flatten().any(|v| *v == value) {
            continue;
        }
        insert_clean(table, value, hash);
        used += 1;
        if used * 5 >= (table.len() - 1) * 3 {
            let minused = if used > 50000 { used * 2 } else { used * 4 };
            let mut size = 8;
            while size <= minused {
                size <<= 1;
            }
            let old = std::mem::replace(table, vec![None; size]);
            for value in old.into_iter().flatten() {
                insert_clean(table, value, hash);
            }
        }
    }
}

/// A host-hashed expression set retaining its table between recursive unions.
/// Rebuilding from iteration order loses CPython's table size and collision
/// history, which can change the first symbol of a multivariate leading term.
#[derive(Clone)]
#[doc(hidden)]
pub struct ExprSetTable(Vec<Option<(crate::Expr, u64)>>);

impl ExprSetTable {
    pub fn from_values(values: Vec<crate::Expr>) -> Option<Self> {
        let hashed = values
            .into_iter()
            .map(|e| structural_hash(&e).map(|h| (e, h)))
            .collect::<Option<Vec<_>>>()?;
        Some(Self(build_table(hashed, &|(_, h)| *h)))
    }

    pub fn union(&mut self, other: Self) {
        union_table(&mut self.0, other.0, &|(_, h)| *h);
    }

    pub fn into_values(self) -> Vec<crate::Expr> {
        self.0.into_iter().flatten().map(|(e, _)| e).collect()
    }
}
