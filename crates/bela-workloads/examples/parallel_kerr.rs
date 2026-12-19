//! PROTOTYPE (docs/design/parallelism.md): the Kerr curvature workload of
//! `examples/workloads/relativity.py` with its independent `simplify`
//! calls run on a pool of worker threads. Not production code.
//!
//!     cargo run --release -p bela-workloads --example parallel_kerr -- THREADS [MODE]
//!
//! `THREADS = 0` runs the plain serial loop (today's code path); `THREADS
//! >= 1` runs every phase through a rayon pool of that size, results
//! collected in index order. MODE is `all` (default), `riemann` (only the
//! Riemann phase is timed in parallel; earlier phases run serially) or
//! `percase` (serial, printing the time of each Riemann case) or `cold`
//! (serial, memos cleared before each Riemann case).
//!
//! It prints the time of each phase and an FNV hash of the `srepr` of
//! every result, so runs with different thread counts can be compared for
//! byte-identical output.
//!
//! The inverse metric is built from the block formula of the (t, phi)
//! block rather than `Matrix.inv()`, then simplified entry by entry: the
//! expressions differ slightly from the Python workload's, but the work
//! (simplify of large rational trigonometric expressions) is the same.

use std::time::Instant;

use bela_core::assume::Fact;
use bela_core::build_simplify::SimplifyOpts;
use bela_core::{Context, Expr};

type R<T> = Result<T, bela_core::Error>;

fn simplify(c: &Context, e: &Expr) -> R<Expr> {
    c.simplify(e, SimplifyOpts::default())
}

fn diff(c: &Context, e: &Expr, x: &Expr) -> R<Expr> {
    Ok(c.diff_each(std::slice::from_ref(e), x)?.pop().unwrap())
}

/// Run `f(0..n)`, serially or on `pool`, results in index order.
fn map<T: Send>(
    pool: Option<&rayon::ThreadPool>,
    n: usize,
    f: impl Fn(usize) -> T + Sync + Send,
) -> Vec<T> {
    match pool {
        None => (0..n).map(f).collect(),
        Some(p) => {
            use rayon::prelude::*;
            p.install(|| (0..n).into_par_iter().map(f).collect())
        }
    }
}

fn fnv(h: &mut u64, s: &str) {
    for b in s.bytes().chain([0xff]) {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x100_0000_01b3);
    }
}

fn main() -> R<()> {
    let args: Vec<String> = std::env::args().collect();
    let threads: usize = args.get(1).map_or(0, |s| s.parse().unwrap());
    let mode = args.get(2).map_or("all", String::as_str);
    let pool = (threads > 0).then(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .stack_size(64 << 20)
            .build()
            .unwrap()
    });
    let early = if mode == "all" { pool.as_ref() } else { None };
    let late = if matches!(mode, "percase" | "cold") {
        None
    } else {
        pool.as_ref()
    };

    let c = Context::global();
    let pos = [(Fact::Positive, true)];
    let (t, r, th, ph) = (
        c.symbol("t"),
        c.symbol("r"),
        c.symbol("theta"),
        c.symbol("phi"),
    );
    let (m, a) = (c.symbol_with("M", &pos)?, c.symbol_with("a", &pos)?);
    let x = [t, r.clone(), th.clone(), ph];
    let i = |v: i64| c.integer(v);
    let zero = i(0);

    let sigma = r.powi(2) + a.powi(2) * th.cos().powi(2);
    let delta = r.powi(2) - i(2) * &m * &r + a.powi(2);
    let s2 = th.sin().powi(2);
    let mut g = vec![vec![zero.clone(); 4]; 4];
    g[0][0] = -(i(1) - i(2) * &m * &r / &sigma);
    g[0][3] = -i(2) * &m * &a * &r * &s2 / &sigma;
    g[3][0] = g[0][3].clone();
    g[1][1] = &sigma / &delta;
    g[2][2] = sigma.clone();
    g[3][3] = (r.powi(2) + a.powi(2) + i(2) * &m * &r * a.powi(2) * &s2 / &sigma) * &s2;

    let total = Instant::now();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;

    // Inverse metric: block formula, then simplify each entry.
    let t0 = Instant::now();
    let det = &g[0][0] * &g[3][3] - g[0][3].powi(2);
    let mut raw = vec![vec![zero.clone(); 4]; 4];
    raw[0][0] = &g[3][3] / &det;
    raw[3][3] = &g[0][0] / &det;
    raw[0][3] = -(&g[0][3] / &det);
    raw[3][0] = raw[0][3].clone();
    raw[1][1] = i(1) / &g[1][1];
    raw[2][2] = i(1) / &g[2][2];
    let ginv_flat = map(early, 16, |k| simplify(c, &raw[k / 4][k % 4]));
    let ginv: Vec<Vec<Expr>> = ginv_flat
        .into_iter()
        .collect::<R<Vec<_>>>()?
        .chunks(4)
        .map(<[Expr]>::to_vec)
        .collect();
    let t_inv = t0.elapsed().as_secs_f64();

    // Christoffel symbols: 64 simplify calls.
    let t0 = Instant::now();
    let dg: Vec<Vec<Vec<Expr>>> = (0..4)
        .map(|p| {
            (0..4)
                .map(|q| {
                    (0..4)
                        .map(|k| diff(c, &g[p][q], &x[k]))
                        .collect::<R<Vec<_>>>()
                })
                .collect::<R<Vec<_>>>()
        })
        .collect::<R<Vec<_>>>()?;
    let gamma_flat = map(early, 64, |k| {
        let (aa, b, cc) = (k / 16, k / 4 % 4, k % 4);
        let mut s = zero.clone();
        for d in 0..4 {
            s = s + &ginv[aa][d] * (&dg[d][b][cc] + &dg[d][cc][b] - &dg[b][cc][d]);
        }
        simplify(c, &(s / i(2)))
    })
    .into_iter()
    .collect::<R<Vec<_>>>()?;
    let gamma = |p: usize, q: usize, s: usize| &gamma_flat[p * 16 + q * 4 + s];
    let t_gamma = t0.elapsed().as_secs_f64();

    // Riemann tensor: 96 simplify calls (c < d).
    let t0 = Instant::now();
    let mut idx = vec![];
    for aa in 0..4 {
        for b in 0..4 {
            for cc in 0..4 {
                for d in cc + 1..4 {
                    idx.push((aa, b, cc, d));
                }
            }
        }
    }
    let raw_riemann: Vec<Expr> = idx
        .iter()
        .map(|&(aa, b, cc, d)| {
            let mut v = diff(c, gamma(aa, b, d), &x[cc])? - diff(c, gamma(aa, b, cc), &x[d])?;
            for e in 0..4 {
                v = v + gamma(aa, cc, e) * gamma(e, b, d) - gamma(aa, d, e) * gamma(e, b, cc);
            }
            Ok(v)
        })
        .collect::<R<Vec<_>>>()?;
    let t_build = t0.elapsed().as_secs_f64();
    let t0 = Instant::now();
    let riemann = map(late, idx.len(), |k| {
        if mode == "cold" {
            // Serial, with the memos emptied before each case: what a
            // worker that never saw the other cases would pay.
            bela_core::clear_caches();
        }
        let t = Instant::now();
        let out = simplify(c, &raw_riemann[k]);
        if mode == "percase" {
            println!("case {k:3} {:?}: {:.3}s", idx[k], t.elapsed().as_secs_f64());
        }
        out
    })
    .into_iter()
    .collect::<R<Vec<_>>>()?;
    let t_riemann = t0.elapsed().as_secs_f64();

    for e in ginv.iter().flatten().chain(&gamma_flat).chain(&riemann) {
        fnv(&mut hash, &bela_core::display::srepr(e));
    }
    let nonzero = riemann.iter().filter(|e| !e.is_zero()).count();
    println!(
        "threads={threads} mode={mode} inv={t_inv:.3}s gamma={t_gamma:.3}s \
         riemann_build={t_build:.3}s riemann_simplify={t_riemann:.3}s \
         total={:.3}s nonzero={nonzero} hash={hash:016x}",
        total.elapsed().as_secs_f64()
    );
    Ok(())
}
