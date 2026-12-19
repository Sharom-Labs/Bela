//! Concurrent stress tests for the intern table: nodes built and dropped by
//! many threads at once must keep one representative per equality class.
//!
//! Two races these guard against:
//! - a node's destructor releasing its `anchor` before taking the shard lock,
//!   while another thread reads that anchor under the lock to file a new
//!   equal node (a data race; reading it as gone makes the new node a second
//!   representative of a live class);
//! - keyed interning (`Subs`, keyed user classes, subclass symbols) keying
//!   its candidates outside the lock and then publishing without noticing a
//!   representative another thread published meanwhile.
//!
//! Set `BELA_RACE_ROUNDS` to run more rounds.

use std::sync::{Arc, Barrier};
use std::thread;

use bela_core::assume::Fact;
use bela_core::{Context, Expr};

const THREADS: usize = 8;

fn rounds(default: usize) -> usize {
    std::env::var("BELA_RACE_ROUNDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// Assumption sets whose closures all equal that of `positive=True`: the
/// symbols named alike with them are equal, but distinct objects.
const POSITIVE_VARIANTS: &[&[(Fact, bool)]] = &[
    &[(Fact::Positive, true), (Fact::Real, true)],
    &[(Fact::Positive, true), (Fact::Nonzero, true)],
    &[(Fact::Positive, true), (Fact::Nonnegative, true)],
    &[(Fact::Positive, true), (Fact::Complex, true)],
    &[(Fact::Positive, true), (Fact::Finite, true)],
    &[(Fact::Positive, true), (Fact::Hermitian, true)],
    &[(Fact::Positive, true), (Fact::ExtendedReal, true)],
];

/// Variants of a held representative, made and dropped concurrently, all
/// join its class: none becomes a representative of its own.
#[test]
fn concurrent_variants_join_the_live_representative() {
    let c = Context::new();
    let names: Vec<String> = (0..16).map(|i| format!("v{i}")).collect();
    // The representatives, held throughout.
    let reps: Vec<Expr> = names
        .iter()
        .map(|n| c.symbol_with(n, &[(Fact::Positive, true)]).unwrap())
        .collect();
    let rounds = rounds(400);
    let barrier = Arc::new(Barrier::new(THREADS));
    thread::scope(|s| {
        for t in 0..THREADS {
            let (c, names, reps, barrier) = (&c, &names, &reps, barrier.clone());
            s.spawn(move || {
                barrier.wait();
                for r in 0..rounds {
                    for (i, (n, rep)) in names.iter().zip(reps).enumerate() {
                        let given = POSITIVE_VARIANTS[(t + r + i) % POSITIVE_VARIANTS.len()];
                        let v = c.symbol_with(n, given).unwrap();
                        assert!(v == *rep, "{n} {given:?} left its class");
                        // Products of variants are variants of the product
                        // of the representatives.
                        let w = c.mul([v.clone(), c.symbol("y")]).unwrap();
                        let wr = c.mul([rep.clone(), c.symbol("y")]).unwrap();
                        assert!(w == wr, "{w} left its class");
                        drop((v, w, wr));
                    }
                }
            });
        }
    });
}

/// Classes made, used and dropped whole by many threads at once: whatever
/// thread builds a class's first node, all its nodes are equal.
#[test]
fn concurrent_classes_built_and_dropped_stay_whole() {
    let c = Context::new();
    let rounds = rounds(300);
    let barrier = Arc::new(Barrier::new(THREADS));
    thread::scope(|s| {
        for t in 0..THREADS {
            let (c, barrier) = (&c, barrier.clone());
            s.spawn(move || {
                barrier.wait();
                for r in 0..rounds {
                    let name = format!("u{}", r % 8);
                    let a = POSITIVE_VARIANTS[t % POSITIVE_VARIANTS.len()];
                    let b = POSITIVE_VARIANTS[(t + 1) % POSITIVE_VARIANTS.len()];
                    let x = c.symbol_with(&name, a).unwrap();
                    let y = c.symbol_with(&name, b).unwrap();
                    let z = c.symbol_with(&name, &[(Fact::Positive, true)]).unwrap();
                    assert!(x == y && y == z && x == z, "{name} split");
                    let p = c.pow(&x, &c.integer(2)).unwrap();
                    let q = c.pow(&z, &c.integer(2)).unwrap();
                    assert!(p == q, "{p} split");
                }
            });
        }
    });
}

/// `Subs` with different arguments but the same equality key, built at once
/// by many threads: all equal, whichever is published first.
#[test]
fn concurrent_equal_key_subs_are_equal() {
    let rounds = rounds(200);
    for r in 0..rounds {
        // A fresh table each round, so no class exists before the threads
        // build their Subs.
        let c = Context::new();
        let barrier = Arc::new(Barrier::new(THREADS));
        let built: Vec<Expr> = thread::scope(|s| {
            let handles: Vec<_> = (0..THREADS)
                .map(|t| {
                    let (c, barrier) = (&c, barrier.clone());
                    s.spawn(move || {
                        // Subs(x_t**2 + x_t, x_t, r): equal for every t.
                        let x = c.symbol(&format!("x{t}"));
                        let e = c
                            .add([c.pow(&x, &c.integer(2)).unwrap(), x.clone()])
                            .unwrap();
                        let pt = c.integer(r as i64);
                        barrier.wait();
                        c.subs_node(&e, &[x], &[pt]).unwrap()
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for (i, a) in built.iter().enumerate() {
            for b in &built[i + 1..] {
                assert!(a == b, "round {r}: {a} != {b}");
            }
        }
    }
}

/// Equal-key `Subs` built and dropped concurrently while their classes
/// come and go: every Subs a thread holds equals the other threads'.
#[test]
fn concurrent_subs_churn_keeps_classes_whole() {
    let c = Context::new();
    let rounds = rounds(200);
    let barrier = Arc::new(Barrier::new(THREADS));
    thread::scope(|s| {
        for t in 0..THREADS {
            let (c, barrier) = (&c, barrier.clone());
            s.spawn(move || {
                barrier.wait();
                for r in 0..rounds {
                    let pt = c.integer((r % 5) as i64);
                    let x = c.symbol(&format!("s{t}"));
                    let y = c.symbol(&format!("s{}", t + THREADS));
                    let fx = c.pow(&x, &c.integer(3)).unwrap();
                    let fy = c.pow(&y, &c.integer(3)).unwrap();
                    let a = c.subs_node(&fx, &[x], std::slice::from_ref(&pt)).unwrap();
                    let b = c.subs_node(&fy, &[y], &[pt]).unwrap();
                    assert!(a == b, "{a} != {b}");
                }
            });
        }
    });
}
