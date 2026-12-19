//! PROTOTYPE (docs/design/parallelism.md): the cost of handing work to a
//! rayon pool against the cost of typical engine operations, to choose
//! the size thresholds below which an element-wise operation stays serial.
//! Not production code.
//!
//!     cargo run --release -p bela-workloads --example parallel_granularity -- [THREADS]

use std::time::Instant;

use bela_core::Context;
use bela_core::build_simplify::SimplifyOpts;

fn per_call(reps: usize, mut f: impl FnMut()) -> f64 {
    f();
    let t = Instant::now();
    for _ in 0..reps {
        f();
    }
    t.elapsed().as_secs_f64() / reps as f64
}

fn main() {
    let threads: usize = std::env::args().nth(1).map_or(4, |s| s.parse().unwrap());
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(64 << 20)
        .build()
        .unwrap();
    use rayon::prelude::*;

    // Dispatch: an empty install, and a par_iter over n trivial items.
    let install = per_call(20_000, || {
        pool.install(|| std::hint::black_box(1));
    });
    println!(
        "pool.install (empty), {threads} threads: {:.2} us",
        install * 1e6
    );
    for n in [1usize, 4, 16, 64, 256] {
        let t = per_call(5_000, || {
            let v: Vec<usize> =
                pool.install(|| (0..n).into_par_iter().map(std::hint::black_box).collect());
            std::hint::black_box(v);
        });
        println!("par_iter collect of {n:3} trivial items: {:.2} us", t * 1e6);
    }

    // Typical operation costs (warm caches cleared each time where they
    // would hide the work).
    let c = Context::global();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let small = (&x + 1).powi(2) * (&y - 2);
    let t = per_call(20_000, || {
        std::hint::black_box(&small + &x);
    });
    println!("x + small (construction):     {:.2} us", t * 1e6);
    let t = per_call(2_000, || {
        bela_core::clear_caches();
        std::hint::black_box(c.expand(&small).unwrap());
    });
    println!("expand small (cold memo):     {:.2} us", t * 1e6);
    let t = per_call(2_000, || {
        bela_core::clear_caches();
        std::hint::black_box(c.diff_each(std::slice::from_ref(&small), &x).unwrap());
    });
    println!("diff small (cold memo):       {:.2} us", t * 1e6);
    let tr = x.sin().powi(2) + x.cos().powi(2) + &y / (&y + 1);
    let t = per_call(200, || {
        bela_core::clear_caches();
        std::hint::black_box(c.simplify(&tr, SimplifyOpts::default()).unwrap());
    });
    println!("simplify sin^2+cos^2+y/(y+1) (cold): {:.2} us", t * 1e6);
    let t = per_call(200, || {
        bela_core::clear_caches();
        std::hint::black_box(c.simplify(&small, SimplifyOpts::default()).unwrap());
    });
    println!("simplify small polynomial (cold): {:.2} us", t * 1e6);

    // 16 entries of each through the pool vs serially.
    let entries: Vec<_> = (0..16).map(|k| (&x + k).powi(2) * (&y - k)).collect();
    for (name, op) in [("expand", 0usize), ("diff", 1), ("simplify", 2)] {
        let run = |e: &bela_core::Expr| match op {
            0 => c.expand(e).unwrap(),
            1 => c
                .diff_each(std::slice::from_ref(e), &x)
                .unwrap()
                .pop()
                .unwrap(),
            _ => c.simplify(e, SimplifyOpts::default()).unwrap(),
        };
        let reps = if op == 2 { 50 } else { 500 };
        let s = per_call(reps, || {
            bela_core::clear_caches();
            std::hint::black_box(entries.iter().map(run).collect::<Vec<_>>());
        });
        let p = per_call(reps, || {
            bela_core::clear_caches();
            pool.install(|| rayon::broadcast(|_| bela_core::clear_caches()));
            std::hint::black_box(pool.install(|| entries.par_iter().map(run).collect::<Vec<_>>()));
        });
        println!(
            "16 x {name}: serial {:.1} us, pool {:.1} us (x{:.2})",
            s * 1e6,
            p * 1e6,
            s / p
        );
    }
}
