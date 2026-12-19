//! CPython's iteration order of a `set` of integer pairs: `diop_DN`
//! returns the solutions of `cornacchia` (a set) in the order a `for` loop
//! over that set visits them, which is the order of the hash table slots.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, ToPrimitive as _};

const PRIME_1: u64 = 11400714785074694791;
const PRIME_2: u64 = 14029467366897019727;
const PRIME_5: u64 = 2870177450012600261;
const LINEAR_PROBES: usize = 9;
const PERTURB_SHIFT: u32 = 5;
const MINSIZE: usize = 8;

/// `hash(n)` of a Python int.
fn int_hash(n: &BigInt) -> i64 {
    let m = BigInt::from((1u64 << 61) - 1);
    let r = n.abs().mod_floor(&m).to_i64().expect("below 2**61");
    let h = if n.is_negative() { -r } else { r };
    if h == -1 { -2 } else { h }
}

/// `hash(t)` of a tuple of Python ints (xxHash-based `tuple_hash`).
fn tuple_hash(t: &[BigInt]) -> i64 {
    let mut acc = PRIME_5;
    for x in t {
        let lane = int_hash(x) as u64;
        acc = acc.wrapping_add(lane.wrapping_mul(PRIME_2));
        acc = acc.rotate_left(31);
        acc = acc.wrapping_mul(PRIME_1);
    }
    acc = acc.wrapping_add((t.len() as u64) ^ (PRIME_5 ^ 3527539));
    if acc == u64::MAX {
        return 1546275796;
    }
    acc as i64
}

/// `set_insert_clean`: the slot a new key takes in a table without
/// dummies.
fn insert_clean(table: &mut [Option<usize>], hash: i64, item: usize) {
    let mask = table.len() - 1;
    let mut perturb = hash as u64;
    let mut i = (hash as u64 as usize) & mask;
    loop {
        if table[i].is_none() {
            table[i] = Some(item);
            return;
        }
        if i + LINEAR_PROBES <= mask {
            for j in 1..=LINEAR_PROBES {
                if table[i + j].is_none() {
                    table[i + j] = Some(item);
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

/// The distinct `items`, added in order to an empty `set`, in its
/// iteration order.
pub fn py_set_order(items: &[(BigInt, BigInt)]) -> Vec<(BigInt, BigInt)> {
    let hashes: Vec<i64> = items
        .iter()
        .map(|(a, b)| tuple_hash(&[a.clone(), b.clone()]))
        .collect();
    let mut table: Vec<Option<usize>> = vec![None; MINSIZE];
    let mut used = 0usize;
    for (k, item) in items.iter().enumerate() {
        // `set_add_entry`: an equal key leaves the set as it is
        let mask = table.len() - 1;
        let mut perturb = hashes[k] as u64;
        let mut i = (hashes[k] as u64 as usize) & mask;
        let slot = 'probe: loop {
            let probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            for j in 0..=probes {
                match table[i + j] {
                    None => break 'probe Some(i + j),
                    Some(o) if items[o] == *item => break 'probe None,
                    _ => {}
                }
            }
            perturb >>= PERTURB_SHIFT;
            i = (i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize))
                & mask;
        };
        let Some(slot) = slot else { continue };
        table[slot] = Some(k);
        used += 1;
        if used * 5 >= mask * 3 {
            // `set_table_resize(so, used*4)` (fill == used: no dummies)
            let minused = if used > 50000 { used * 2 } else { used * 4 };
            let mut newsize = MINSIZE;
            while newsize <= minused {
                newsize <<= 1;
            }
            let old = std::mem::replace(&mut table, vec![None; newsize]);
            for o in old.into_iter().flatten() {
                insert_clean(&mut table, hashes[o], o);
            }
        }
    }
    table
        .into_iter()
        .flatten()
        .map(|k| items[k].clone())
        .collect()
}

#[cfg(test)]
#[path = "pyset/tests.rs"]
mod tests;
