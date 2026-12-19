//! PROTOTYPE (docs/design/parallelism.md): how the shared intern table and
//! the context's reference count behave when several threads build
//! expressions at once. Not production code.
//!
//!     cargo run --release -p bela-workloads --example parallel_contention -- THREADS CTX WORK [REPS]
//!
//! Every thread does the same amount of work (`REPS` repetitions of
//! `WORK`), so with perfect scaling the wall time stays constant as
//! THREADS grows. CTX is `global` (all threads intern into
//! `Context::global()`, building identical nodes: the most contended
//! case), `distinct` (the global context, but each thread uses its own
//! symbol names, so the nodes differ while the table and context refcount
//! are shared) or `own` (each thread its own `Context::new()`: nothing
//! shared but the allocator, an upper bound for sharding/arenas).
//!
//! WORK is `expand` (expand `(x0 + ... + x4 + 1)**10`: many small node
//! creations), `kin` (the kinematic chain with 6 joints and its 3x12
//! Jacobian, as in `bench/kinematic.py`) or `simplify` (simplify of a
//! trigonometric rational expression).

use std::time::Instant;

use bela_core::Context;
use bela_core::build_simplify::SimplifyOpts;

fn work(c: &Context, kind: &str, tag: &str) -> u64 {
    let s = |n: &str| c.symbol(&format!("{n}{tag}"));
    match kind {
        "expand" => {
            let mut e = c.integer(1);
            for k in 0..5 {
                e = e + s(&format!("x{k}_"));
            }
            let r = c.expand(&e.powi(10)).unwrap();
            r.args().len() as u64
        }
        "kin" => {
            let (inputs, outputs) = bela_workloads::kinematic::build(c, 6, 2);
            let mut n = 0;
            for x in &inputs {
                n += c.diff_each(&outputs, x).unwrap().len() as u64;
            }
            n
        }
        "simplify" => {
            let (x, y) = (s("x"), s("y"));
            let e = (x.sin().powi(2) + x.cos().powi(2)) * (y.powi(2) - 1) / (&y - 1)
                + (x.sin() * y.cos() + x.cos() * y.sin()).powi(2)
                - (&x + &y).sin().powi(2)
                + (x.tan() * x.cos()) / x.sin();
            let r = c.simplify(&e, SimplifyOpts::default()).unwrap();
            bela_core::display::srepr(&r).len() as u64
        }
        _ => panic!("unknown work {kind}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let threads: usize = args[1].parse().unwrap();
    let ctx_mode = args[2].clone();
    let kind = args[3].clone();
    let reps: usize = args.get(4).map_or(5, |s| s.parse().unwrap());
    let barrier = std::sync::Barrier::new(threads);
    let t0 = Instant::now();
    let per: Vec<(f64, u64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|i| {
                let (ctx_mode, kind, barrier) = (&ctx_mode, &kind, &barrier);
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(sc, move || {
                        let own;
                        let c = if ctx_mode == "own" {
                            own = Context::new();
                            &own
                        } else {
                            Context::global()
                        };
                        let tag = if ctx_mode == "distinct" {
                            format!("_t{i}")
                        } else {
                            String::new()
                        };
                        barrier.wait();
                        let t = Instant::now();
                        let mut n = 0;
                        for _ in 0..reps {
                            n += work(c, kind, &tag);
                            // Free each repetition's nodes, as a session would.
                            bela_core::clear_caches();
                        }
                        (t.elapsed().as_secs_f64(), n)
                    })
                    .unwrap()
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let wall = t0.elapsed().as_secs_f64();
    let mean = per.iter().map(|p| p.0).sum::<f64>() / threads as f64;
    println!(
        "threads={threads} ctx={ctx_mode} work={kind} reps={reps} wall={wall:.3}s mean_thread={mean:.3}s check={}",
        per[0].1
    );
}
