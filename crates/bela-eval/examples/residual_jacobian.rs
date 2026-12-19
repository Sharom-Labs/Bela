//! Benchmark matching `just/benchmarks/bench_compiled_evaluator.py`.
use std::{hint::black_box, time::Instant};
use bela_core::Context;
use bela_eval::{JacobianProgram, Scratch};

#[path = "support/robot.rs"]
mod robot;

const N: usize = 16_384;

type Output = [f64; 6];

fn hand(x: f64, y: f64) -> Output {
    let u = x + y;
    let ey = y.exp();
    let d = 2.0 * u + u.cos();
    [u * u + u.sin(), x * u + ey, d, d, u + x, x + ey]
}

fn hand_batch(xs: &[f64], ys: &[f64], cols: &mut [Vec<f64>; 6]) {
    let [a, b, c, d, e, f] = cols;
    for i in 0..xs.len() {
        [a[i], b[i], c[i], d[i], e[i], f[i]] = hand(xs[i], ys[i]);
    }
}

fn median(reps: u32, mut run: impl FnMut()) -> f64 {
    for _ in 0..reps {
        run();
    }
    let mut samples = [0.0; 9];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..reps {
            run();
        }
        *sample = start.elapsed().as_secs_f64() * 1e9 / f64::from(reps);
    }
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn main() {
    let ctx = Context::new();
    let (x, y) = (ctx.symbol("x"), ctx.symbol("y"));
    let u = &x + &y;
    let ey = y.exp();
    let d = ctx.int(2) * &u + u.cos();
    let residuals = [u.powi(2) + u.sin(), &x * &u + &ey];
    let rows = [vec![d.clone(), d], vec![&u + &x, &x + &ey]];
    let inputs = [x, y];
    let build = || JacobianProgram::from_symbolic(&inputs, &residuals, &rows).unwrap();
    let compiled = build();
    let p = compiled.program();
    let xs: Vec<_> = (0..N).map(|i| (i % 127) as f64 / 64.0 - 1.0).collect();
    let ys: Vec<_> = (0..N).map(|i| (i % 109) as f64 / 64.0 - 0.75).collect();
    let mut tape_cols: [Vec<f64>; 6] = std::array::from_fn(|_| vec![0.0; N]);
    let mut hand_cols = tape_cols.clone();
    let mut cols = tape_cols.each_mut().map(Vec::as_mut_slice);
    let mut scratch = Scratch::default();
    p.evaluate_batch_into(N, &[&xs, &ys], &mut cols, &mut scratch)
        .unwrap();
    hand_batch(&xs, &ys, &mut hand_cols);
    for i in 0..N {
        let want = hand(xs[i], ys[i]);
        let point = p.evaluate(&[xs[i], ys[i]]).unwrap();
        for j in 0..6 {
            let tol = 2e-12 * want[j].abs().max(1.0);
            assert!((point[j] - want[j]).abs() <= tol);
            assert!((cols[j][i] - want[j]).abs() <= tol);
            assert_eq!(hand_cols[j][i], want[j]);
        }
    }
    println!(
        "{} instructions, {} registers, {N} batch points",
        p.instructions().len(),
        p.register_count()
    );
    println!(
        "tape compile: {:.1} us",
        median(8000, || {
            black_box(build());
        }) / 1e3
    );
    let mut scalar = [0.0; 6];
    let mut scalar_scratch = Scratch::default();
    println!(
        "tape scalar: {:.1} ns",
        median(300_000, || {
            p.evaluate_into(black_box(&[0.25, 0.375]), &mut scalar, &mut scalar_scratch)
                .unwrap();
            black_box(scalar);
        })
    );
    println!(
        "hand Rust scalar: {:.1} ns",
        median(300_000, || {
            let [x, y] = black_box([0.25, 0.375]);
            black_box(hand(x, y));
        })
    );
    println!(
        "tape batch: {:.1} us",
        median(256, || {
            p.evaluate_batch_into(N, black_box(&[&xs, &ys]), &mut cols, &mut scratch)
                .unwrap();
            black_box(&cols);
        }) / 1e3
    );
    println!(
        "hand Rust batch: {:.1} us",
        median(256, || {
            hand_batch(black_box(&xs), black_box(&ys), &mut hand_cols);
            black_box(&hand_cols);
        }) / 1e3
    );
    robot::run();
}
