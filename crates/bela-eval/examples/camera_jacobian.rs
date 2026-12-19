//! Bundle-adjustment kernel generator; driven by just/benchmarks/bench_camera_jacobian.py.
use std::{
    fs,
    hint::black_box,
    path::Path,
    time::{Duration, Instant},
};
use bela_core::{Context, diff::diff_many};
use bela_eval::{JacobianCodegen, JacobianProgram, stability};
use bela_simplify::factor::FactorContext;

fn build_workload(workload: &str) -> bela_core::Result<(String, String, Duration)> {
    let start = Instant::now();
    let c = Context::new();
    let (inputs, residuals) = match workload {
        "camera" => {
            let inputs = ["yaw", "x", "y", "z", "tx", "ty", "tz"].map(|name| c.symbol(name));
            let [yaw, x, y, z, tx, ty, tz] = &inputs;
            let horizontal = yaw.cos() * x + yaw.sin() * z + tx;
            let depth = yaw.cos() * z - yaw.sin() * x + tz;
            (
                inputs.to_vec(),
                vec![
                    // Center the numerator before dividing. Keep the coefficients
                    // integral so the emitted FMA does not bake in a rounded 3/26.
                    c.int(20) * (c.int(26) * horizontal - c.int(3) * &depth) / &depth,
                    c.int(515) * (y + ty) / depth + c.int(35),
                ],
            )
        }
        "arm" => {
            let inputs = ["q1", "q2", "q3"].map(|name| c.symbol(name));
            let [q1, q2, q3] = &inputs;
            let q12 = q1 + q2;
            let q123 = &q12 + q3;
            (
                inputs.to_vec(),
                vec![
                    c.int(4) * q1.cos() + c.int(3) * q12.cos() + c.int(2) * q123.cos() - c.int(6),
                    c.int(4) * q1.sin() + c.int(3) * q12.sin() + c.int(2) * q123.sin() - c.int(2),
                    q123 - c.rational(1, 5)?,
                ],
            )
        }
        "imu" => {
            let inputs = [
                "yaw", "omega", "ax", "ay", "bg", "bx", "by", "dvx", "dvy", "dyaw",
            ]
            .map(|name| c.symbol(name));
            let [yaw, omega, ax, ay, bg, bx, by, dvx, dvy, dyaw] = &inputs;
            let dt = c.rational(1, 100)?;
            let turn = &dt * (omega - bg);
            let mid = yaw + &turn * c.half();
            let a = ax - bx;
            let b = ay - by;
            (
                inputs.to_vec(),
                vec![
                    &dt * (mid.cos() * &a - mid.sin() * &b) - dvx,
                    &dt * (mid.sin() * a + mid.cos() * b) - dvy,
                    turn - dyaw,
                ],
            )
        }
        "landmark" | "pinhole" => {
            // Unit quaternion in a rational three-coordinate SO(3) chart.
            let inputs = [
                "a", "b", "c", "tx", "ty", "tz", "x", "y", "z", "u", "v", "w", "sigma",
            ]
            .map(|name| c.symbol(name));
            let [a, b, d, tx, ty, tz, x, y, z, u, v, w, sigma] = &inputs;
            let sq = a.powi(2) + b.powi(2) + d.powi(2);
            let denominator = &sq + c.int(1);
            let point = [x - tx, y - ty, z - tz];
            let axis = [a, b, d];
            let cross =
                |q: &[&bela_core::Expr; 3], v: &[bela_core::Expr; 3]| -> [bela_core::Expr; 3] {
                    std::array::from_fn(|i| {
                        q[(i + 1) % 3] * &v[(i + 2) % 3] - q[(i + 2) % 3] * &v[(i + 1) % 3]
                    })
                };
            if workload == "landmark" {
                let inv = denominator.powi(-1);
                let q = [2 * a * &inv, 2 * b * &inv, 2 * d * &inv];
                let qr = [&q[0], &q[1], &q[2]];
                let qw = (c.int(1) - sq) * inv;
                let t = cross(&qr, &point).map(|v| 2 * v);
                let tt = cross(&qr, &t);
                let [px, py, pz] = std::array::from_fn(|i| &point[i] - &qw * &t[i] + &tt[i]);
                (
                    inputs.to_vec(),
                    vec![(px - u) / sigma, (py - v) / sigma, (pz - w) / sigma],
                )
            } else {
                // Perspective cancels the common squared quaternion-chart denominator.
                // The dot/cross form also shares the dot product across all three axes.
                let diag = denominator.powi(2) - 8 * &sq;
                let skew = 4 * (c.int(1) - sq);
                let along = 8 * (a * &point[0] + b * &point[1] + d * &point[2]);
                let cross = cross(&axis, &point);
                let [px, py, pz] = std::array::from_fn(|i| {
                    &diag * &point[i] + &along * axis[i] - &skew * &cross[i]
                });
                (
                    inputs[..11].to_vec(),
                    vec![520 * px / &pz - u, 515 * py / pz - v],
                )
            }
        }
        _ => {
            return Err(bela_core::Error::InvalidArgument(
                "expected camera, arm, imu, landmark, or pinhole".into(),
            ));
        }
    };
    let kernel = JacobianCodegen::compile(&inputs, &residuals)?;
    let derivation = start.elapsed();
    Ok((kernel.emit_c()?, kernel.emit_rust()?, derivation))
}

fn build(stable: bool) -> bela_core::Result<(String, String, usize, usize)> {
    let ctx = Context::new();
    let inputs = ["yaw", "x", "y", "z", "tx", "ty", "tz"].map(|name| ctx.symbol(name));
    let [yaw, x, y, z, tx, ty, tz] = &inputs;
    // One calibrated pinhole camera and one landmark. Positive camera-space
    // depth is a precondition of the solver, not checked by the kernel.
    let horizontal = yaw.cos() * x + yaw.sin() * z + tx;
    let depth = yaw.cos() * z - yaw.sin() * x + tz;
    let residuals = [
        ctx.int(520) * horizontal / &depth - ctx.int(60),
        ctx.int(515) * (y + ty) / depth + ctx.int(35),
    ];
    let mut rows = [Vec::new(), Vec::new()];
    for input in &inputs {
        for (row, entry) in rows.iter_mut().zip(diff_many(&residuals, input)?) {
            row.push(entry);
        }
    }
    let mut residuals = residuals;
    let mut rewrites = 0;
    for entry in residuals.iter_mut().chain(rows.iter_mut().flatten()) {
        *entry = ctx.factor_terms_pub(entry)?;
    }
    // Keep the entire residual/Jacobian as one CSE unit. The optional pass
    // scores symbolic alternatives, then CSE is rebuilt if any root changes.
    let mut kernel = JacobianProgram::from_symbolic(&inputs, &residuals, &rows)?;
    if stable {
        let samples: [&[f64]; 3] = [
            &[0.1, 0.4, -0.25, 3., 0.2, -0.1, 0.5],
            &[-0.2, -0.6, 0.45, 4., -0.2, 0.15, 0.7],
            &[0., 0., 0., 2., 0., 0., 0.],
        ];
        for entry in residuals.iter_mut().chain(rows.iter_mut().flatten()) {
            let plan = stability::optimize(&inputs, entry, &samples)?;
            rewrites += usize::from(plan.report.rewrite.is_some());
            *entry = plan.expression;
        }
        if rewrites > 0 {
            kernel = JacobianProgram::from_symbolic(&inputs, &residuals, &rows)?;
        }
    }
    let p = kernel.program();
    Ok((
        p.emit_c()?,
        p.emit_rust()?,
        p.instructions().len(),
        rewrites,
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let dir = args.next().ok_or("expected output directory")?;
    let mode = args.next().unwrap_or_else(|| "camera".into());
    let mode = mode.to_str().ok_or("expected a UTF-8 workload name")?;
    let json = args.next().is_some_and(|arg| arg == "--metrics-json");
    let build = || {
        let start = Instant::now();
        if mode == "--stability" || mode == "--ordered" {
            let (c, rust, _, _) = build(mode == "--stability")?;
            Ok((c, rust, start.elapsed()))
        } else {
            build_workload(mode)
        }
    };
    bela_simplify::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let (c, rust, _) = build()?;
    let mut samples = Vec::new();
    let mut derivations = Vec::new();
    for _ in 0..9 {
        let start = Instant::now();
        let (_, _, derivation) = black_box(build()?);
        derivations.push(derivation.as_secs_f64() * 1e3);
        samples.push(start.elapsed().as_secs_f64() * 1e3);
    }
    samples.sort_by(f64::total_cmp);
    derivations.sort_by(f64::total_cmp);
    fs::create_dir_all(&dir)?;
    fs::write(Path::new(&dir).join("sympy_bela.c"), c)?;
    fs::write(Path::new(&dir).join("sympy_bela.rs"), rust)?;
    if json {
        println!(
            r#"{{"generation_ms":{:.6},"derivation_ms":{:.6}}}"#,
            samples[4], derivations[4]
        );
    } else {
        println!("bela generation (C + Rust): {:.3} ms", samples[4]);
    }
    Ok(())
}
