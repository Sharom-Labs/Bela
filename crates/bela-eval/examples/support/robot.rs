//! Planar 12-revolute-joint arm: XY positions at six link tips and the full
//! 12-by-12 position Jacobian. Mirrored in the Python benchmark.
use std::hint::black_box;
use bela_core::{Context, Expr};
use bela_eval::{JacobianProgram, Scratch};

const JOINTS: usize = 12;
const OUTPUTS: usize = JOINTS * (JOINTS + 1);
const POINTS: usize = 1024;

fn point(i: usize, j: usize) -> f64 {
    ((i * (2 * j + 1) + 7 * j) % 127) as f64 / 128.0 - 0.5
}

fn reference(q: &[f64; JOINTS]) -> [f64; OUTPUTS] {
    let (mut x, mut y) = ([0.0; JOINTS], [0.0; JOINTS]);
    let mut angle = 0.0;
    for j in 0..JOINTS {
        angle += q[j];
        let l = (8 + j) as f64 / 16.0;
        (x[j], y[j]) = (l * angle.cos(), l * angle.sin());
    }
    let mut out = [0.0; OUTPUTS];
    for k in (2..=JOINTS).step_by(2) {
        let (mut cx, mut cy) = (0.0, 0.0);
        for j in (0..k).rev() {
            cx += x[j];
            cy += y[j];
            out[JOINTS + (k - 2) * JOINTS + j] = -cy;
            out[JOINTS + (k - 1) * JOINTS + j] = cx;
        }
        (out[k - 2], out[k - 1]) = (cx, cy);
    }
    out
}

pub fn run() {
    let c = Context::new();
    let q: [Expr; JOINTS] = std::array::from_fn(|j| c.symbol(&format!("q{j}")));
    let (mut x, mut y) = (Vec::new(), Vec::new());
    let mut markers = Vec::new();
    for j in 0..JOINTS {
        let angle = c.add(q[..=j].iter().cloned()).unwrap();
        let length = c.rational(8 + j as i64, 16).unwrap();
        x.push(&length * angle.cos());
        y.push(length * angle.sin());
        if j % 2 == 1 {
            markers.push(c.add(x.iter().cloned()).unwrap());
            markers.push(c.add(y.iter().cloned()).unwrap());
        }
    }
    let jac = JacobianProgram::compile(&q, &markers).unwrap();
    assert_eq!(jac.shape(), (JOINTS, JOINTS));
    let p = jac.program();
    let xs: [Vec<f64>; JOINTS] =
        std::array::from_fn(|j| (0..POINTS).map(|i| point(i, j)).collect());
    let xs = xs.each_ref().map(Vec::as_slice);
    let mut ys = vec![vec![0.0; POINTS]; OUTPUTS];
    let mut ys: Vec<_> = ys.iter_mut().map(Vec::as_mut_slice).collect();
    let mut batch_scratch = Scratch::default();
    p.evaluate_batch_into(POINTS, &xs, &mut ys, &mut batch_scratch)
        .unwrap();
    let mut scalar_scratch = Scratch::default();
    let mut scalar = [0.0; OUTPUTS];
    for i in 0..POINTS {
        let q = std::array::from_fn(|j| xs[j][i]);
        p.evaluate_into(&q, &mut scalar, &mut scalar_scratch)
            .unwrap();
        for (j, want) in reference(&q).into_iter().enumerate() {
            let tol = 2e-12 * want.abs().max(1.0);
            assert!((scalar[j] - want).abs() <= tol);
            assert!((ys[j][i] - want).abs() <= tol);
        }
    }
    let sample = std::array::from_fn::<_, JOINTS, _>(|j| point(5, j));
    println!(
        "robot: {} instructions, {} registers, {POINTS} batch points",
        p.instructions().len(),
        p.register_count()
    );
    println!(
        "robot tape scalar: {:.1} ns",
        super::median(30_000, || {
            p.evaluate_into(black_box(&sample), &mut scalar, &mut scalar_scratch)
                .unwrap();
            black_box(&scalar);
        })
    );
    println!(
        "robot tape batch: {:.1} us",
        super::median(64, || {
            p.evaluate_batch_into(POINTS, black_box(&xs), &mut ys, &mut batch_scratch)
                .unwrap();
            black_box(&ys);
        }) / 1e3
    );
}
