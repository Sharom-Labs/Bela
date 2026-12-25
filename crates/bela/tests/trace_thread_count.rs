//! A traced `simplify` records the same steps at any thread count (T0720):
//! with more than one thread, simplify's argument map ran the arguments'
//! simplify untraced on pool workers, and their steps were missing.

// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(all(target_os = "macos", debug_assertions), allow(linker_messages))]

use bela::{Context, Expr};
use bela_core::Func;
use bela_core::assume::Fact;
use bela_core::ext::simplify::SimplifyOpts;

/// A sum of `atan`s of large rational functions of disjoint symbols: what
/// the argument map runs on workers.
fn phase_sum(c: &Context) -> Expr {
    let terms = (0..4)
        .map(|j| {
            let z = c
                .symbol_with(&format!("trace_z{j}"), &[(Fact::Positive, true)])
                .unwrap();
            let p = c.add_(
                (0..=8)
                    .map(|k| c.mul_(vec![c.int(k + j + 1), c.pow_(&z, &c.int(k))]))
                    .collect(),
            );
            let g = c.add_((0..5).map(|k| c.pow_(&z, &c.int(k))).collect());
            let num = c.expand(&c.mul_(vec![p, g.clone()])).unwrap();
            let den = c
                .expand(&c.mul_(vec![c.add_(vec![z, c.int(j + 2)]), g]))
                .unwrap();
            c.func_(Func::Atan, vec![c.div_(&num, &den)])
        })
        .collect();
    c.add_(terms)
}

#[test]
fn a_traced_simplify_records_the_same_steps_at_any_thread_count() {
    bela_engine::install_all();
    let c = Context::new();
    let e = phase_sum(&c);
    let steps = |threads| {
        bela_core::clear_memos();
        let previous = bela_core::par::set_thread_override(Some(threads));
        let trace = bela_simplify::traces::simplify(&c, &e).unwrap();
        bela_core::par::set_thread_override(previous);
        let steps: Vec<_> = trace
            .steps
            .iter()
            .map(|s| {
                (
                    s.rule.clone(),
                    s.pass.clone(),
                    s.before.clone(),
                    s.after.clone(),
                )
            })
            .collect();
        (trace.result, steps)
    };
    let serial = steps(1);
    // Untraced, this input does run simplify's argument map on the pool.
    bela_core::clear_memos();
    let previous = bela_core::par::set_thread_override(Some(2));
    let regions = bela_core::par::regions_run();
    c.simplify(&e, SimplifyOpts::default()).unwrap();
    assert!(
        bela_core::par::regions_run() > regions,
        "the argument map ran on the pool"
    );
    bela_core::par::set_thread_override(previous);
    assert!(
        serial.1.iter().any(|(_, _, before, _)| before != &e),
        "the arguments' steps are recorded"
    );
    assert_eq!(steps(2), serial);
}
