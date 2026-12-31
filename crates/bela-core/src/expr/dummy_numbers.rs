//! The numbers of automatically made dummies.
//!
//! A number is the `dummy_index`, which is the whole identity of a dummy
//! besides its name and assumptions. Numbers leave the process (`srepr`,
//! pickles, files), so two processes must not give out the same ones: they
//! count from a random 62-bit point, and a forked child from a new one.
//!
//! Hashes decide the order of arguments, which must not differ between runs,
//! so an automatic dummy hashes by its distance from the starting point.

use std::hash::BuildHasher;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::hash::mix;
use crate::number::{Integer, Number};

/// How many numbers after a starting point count as automatic.
const WINDOW: u64 = u32::MAX as u64;

/// How many starting points are remembered.
const REMEMBERED: usize = 64;

/// The starting points of this process, in order, up to the first 0. All but
/// the last are those of the processes it was forked from: their dummies are
/// still alive here, and keep the hashes that they had. Entries never change
/// once they are set.
///
/// There is no lock: the child of a fork would wait forever for one that
/// another thread of its parent held.
static STARTS: [AtomicU64; REMEMBERED] = [const { AtomicU64::new(0) }; REMEMBERED];

/// The starting point in use, or 0 before the first dummy.
static CURRENT: AtomicU64 = AtomicU64::new(0);

fn starts() -> impl Iterator<Item = u64> + Clone {
    let all = STARTS.iter().map(|start| start.load(Ordering::Acquire));
    all.take_while(|start| *start != 0)
}

/// Enter `start` in the first free place. When there is none (after so many
/// forks inside each other), it stays out from the beginning, and its dummies
/// hash like those with a number of their own.
fn remember(start: u64) {
    for place in &STARTS {
        let set = place.compare_exchange(0, start, Ordering::AcqRel, Ordering::Acquire);
        if set.is_ok() {
            return;
        }
    }
}

/// A starting point drawn from `seed`, the time, and the process, whose
/// window overlaps none of `starts`.
fn new_start(seed: u64, starts: impl Iterator<Item = u64> + Clone) -> u64 {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    #[cfg(unix)]
    let process = u64::from(std::process::id());
    #[cfg(not(unix))]
    let process = 0;
    let mut random = mix(mix(seed, time), process);
    loop {
        // Above the numbers that older releases and SymPy give out.
        let start = (1 << 32) + (random >> 2) / 4 * 3;
        if starts.clone().all(|s| s.abs_diff(start) > 2 * WINDOW) {
            return start;
        }
        random = mix(random, time);
    }
}

/// The starting point in use, chosen by the first thread that asks.
#[inline]
fn current_start() -> u64 {
    match CURRENT.load(Ordering::Acquire) {
        0 => first_start(),
        start => start,
    }
}

#[cold]
fn first_start() -> u64 {
    // The seed of the standard hasher comes from the system.
    let seed = std::collections::hash_map::RandomState::new().hash_one(0);
    let mine = new_start(seed, std::iter::empty());
    // Several threads may come here: the first one's is everybody's.
    let first = STARTS[0]
        .compare_exchange(0, mine, Ordering::AcqRel, Ordering::Acquire)
        .map_or_else(|theirs| theirs, |_| mine);
    let set = CURRENT.compare_exchange(0, first, Ordering::AcqRel, Ordering::Acquire);
    set.map_or_else(|theirs| theirs, |_| first)
}

/// The `dummy_index` of the dummy numbered `count` automatically.
pub(crate) fn auto_dummy_index(count: u64) -> u64 {
    current_start() + count
}

/// Number the following dummies from a new random point: called in the child
/// of a fork, which would otherwise give out the numbers that its parent and
/// its siblings do.
pub(crate) fn restart_dummy_numbers() {
    // The parent's random point is seed enough, and nothing is asked of the
    // system, which may take a lock.
    let start = new_start(current_start(), starts());
    remember(start);
    CURRENT.store(start, Ordering::Release);
}

/// The starting point (0 is the first) and the count of an automatic number.
fn automatic(index: &Integer) -> Option<(u64, u64)> {
    let i = u64::try_from(index.to_i64()?).ok()?;
    starts().enumerate().find_map(|(fork, start)| {
        let count = i.checked_sub(start).filter(|count| *count <= WINDOW)?;
        Some((fork as u64, count))
    })
}

/// Whether a dummy has a number that differs from process to process.
pub(crate) fn is_automatic(index: &Integer) -> bool {
    automatic(index).is_some()
}

/// The hash of a `dummy_index`.
pub(super) fn dummy_index_hash(index: &Integer) -> u64 {
    // A number is hashed by the same rule before and after the first dummy.
    current_start();
    match automatic(index) {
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
        let mut starts: Vec<u64> = Vec::new();
        for _ in 0..100 {
            let start = new_start(starts.len() as u64, starts.iter().copied());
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
