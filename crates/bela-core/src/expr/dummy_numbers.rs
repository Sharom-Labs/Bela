//! The numbers of automatically made dummies.
//!
//! A number is the `dummy_index`, which is the whole identity of a dummy
//! besides its name and assumptions. Numbers leave the process (`srepr`,
//! pickles, files), so two processes must not give out the same ones: they
//! count from a random 62-bit point, and a forked child from a new one.
//!
//! Hashes decide the order of arguments, which must not differ between runs,
//! so an automatic dummy hashes by its distance from the starting point.

use std::hash::{BuildHasher, Hasher};
use std::sync::RwLock;

use crate::hash::mix;
use crate::number::{Integer, Number};

/// How many numbers after a starting point count as automatic.
const WINDOW: u64 = u32::MAX as u64;

/// The starting points of this process, the current one last. The others are
/// those of the processes it was forked from: their dummies are still alive
/// here, and keep the hashes that they had.
static STARTS: RwLock<Vec<u64>> = RwLock::new(Vec::new());

/// A random starting point whose window overlaps none of `starts`.
fn new_start(starts: &[u64]) -> u64 {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    // The seed of the standard hasher comes from the system, but a forked
    // child inherits it, so its process number and the time go in too.
    #[cfg(unix)]
    let process = u64::from(std::process::id());
    #[cfg(not(unix))]
    let process = 0;
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(time);
    hasher.write_u64(process);
    let mut random = hasher.finish();
    loop {
        // Above the numbers that older releases and SymPy give out.
        let start = (1 << 32) + (random >> 2) / 4 * 3;
        if starts.iter().all(|s| s.abs_diff(start) > 2 * WINDOW) {
            return start;
        }
        random = mix(random, time);
    }
}

fn with_starts<R>(f: impl Fn(&[u64]) -> R) -> R {
    {
        let starts = STARTS.read().unwrap_or_else(|e| e.into_inner());
        if !starts.is_empty() {
            return f(&starts);
        }
    }
    let mut starts = STARTS.write().unwrap_or_else(|e| e.into_inner());
    if starts.is_empty() {
        starts.push(new_start(&[]));
    }
    f(&starts)
}

/// The `dummy_index` of the dummy numbered `count` automatically.
pub(crate) fn auto_dummy_index(count: u64) -> u64 {
    with_starts(|starts| starts[starts.len() - 1]) + count
}

/// Number the following dummies from a new random point: called in the child
/// of a fork, which would otherwise give out the numbers that its parent and
/// its siblings do.
pub(crate) fn restart_dummy_numbers() {
    let mut starts = STARTS.write().unwrap_or_else(|e| e.into_inner());
    let start = new_start(&starts);
    starts.push(start);
}

/// The hash of a `dummy_index`.
pub(super) fn dummy_index_hash(index: &Integer) -> u64 {
    let automatic = index
        .to_i64()
        .and_then(|i| u64::try_from(i).ok())
        .and_then(|i| {
            with_starts(|starts| {
                let of = |&start: &u64| i.checked_sub(start).filter(|&count| count <= WINDOW);
                starts
                    .iter()
                    .enumerate()
                    .find_map(|(fork, start)| of(start).map(|count| (fork as u64, count)))
            })
        });
    match automatic {
        Some((0, count)) => mix(0xda, count),
        // Dummies of a parent and its child with the same count differ.
        Some((fork, count)) => mix(mix(0xda, count), fork),
        None => Number::Integer(index.clone()).hash64(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;

    fn index(e: &crate::Expr) -> u64 {
        let crate::Node::Symbol(s) = e.node() else {
            panic!("a symbol")
        };
        s.dummy_index().unwrap().to_i64().unwrap() as u64
    }

    #[test]
    fn starting_points_are_large_random_and_apart() {
        let mut starts = Vec::new();
        for _ in 0..100 {
            let start = new_start(&starts);
            assert!((1 << 32..1 << 62).contains(&start));
            starts.push(start);
        }
        // 100 draws of 62 bits don't fall in the lowest 2^52 but by chance 1 in 10.
        assert!(starts.iter().filter(|s| **s > 1 << 52).count() > 90);
    }

    #[test]
    fn a_new_starting_point_keeps_the_dummies_there_are() {
        let c = Context::new();
        let old = c.dummy(Some("t"), &[], None).unwrap();
        let hash = old.structural_hash();
        restart_dummy_numbers();
        let new = c.dummy(Some("t"), &[], None).unwrap();
        assert!(index(&new).abs_diff(index(&old)) > WINDOW);
        assert_ne!(new, old);
        assert_ne!(new.structural_hash(), hash);
        // The old one, made again by its number, is the same node.
        let again = c.dummy(Some("t"), &[], Some(index(&old))).unwrap();
        assert_eq!(again.id(), old.id());
        assert_eq!(again.structural_hash(), hash);
    }
}
