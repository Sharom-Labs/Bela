use bela_core::{Context, Expr};
use bela_eval::{
    Program,
    stability::{Rewrite, measure, optimize},
};

fn verify(label: &str, inputs: &[Expr], expr: &Expr, samples: &[&[f64]], rule: Rewrite) {
    let plan = optimize(inputs, expr, samples).unwrap();
    let report = &plan.report;
    let (before, after) = (&report.before, &report.after);
    println!(
        "{label} | {} | {:.3} | {:.3} | {:.3} | {:.3}",
        before.samples,
        before.mean_bits.unwrap(),
        after.mean_bits.unwrap(),
        before.max_bits.unwrap(),
        after.max_bits.unwrap(),
    );
    assert_eq!(report.rewrite, Some(rule));
    assert_eq!(
        (
            before.unresolved,
            before.non_finite,
            after.unresolved,
            after.non_finite
        ),
        (0, 0, 0, 0)
    );
    assert!(before.mean_bits.unwrap() - after.mean_bits.unwrap() > 1.0);
    assert!(before.max_bits.unwrap() - after.max_bits.unwrap() > 15.0);
    assert!(after.max_bits.unwrap() <= 3.0);
    assert_eq!(
        measure(inputs, expr, samples).unwrap().max_bits,
        before.max_bits
    );
    let baseline = Program::compile(inputs, &[expr.clone()]).unwrap();
    let columns: Vec<Vec<f64>> = (0..inputs.len())
        .map(|i| samples.iter().map(|s| s[i]).collect())
        .collect();
    let columns: Vec<&[f64]> = columns.iter().map(Vec::as_slice).collect();
    let mut out = vec![0.0; samples.len()];
    plan.program
        .evaluate_batch_into(
            samples.len(),
            &columns,
            &mut [&mut out],
            &mut Default::default(),
        )
        .unwrap();
    assert!(
        samples
            .iter()
            .any(|s| baseline.evaluate(s).unwrap() != plan.program.evaluate(s).unwrap())
    );
    for (x, &y) in samples.iter().zip(&out) {
        let want = plan.program.evaluate(x).unwrap()[0];
        assert!((y - want).abs() <= 2.0 * f64::EPSILON * want.abs());
    }
}

#[test]
fn classic_stability_report() {
    let c = Context::new();
    let x = c.symbol("x");
    let inputs = std::slice::from_ref(&x);
    let large: Vec<_> = (32..=60).map(|i| [2f64.powi(i)]).collect();
    let large: Vec<_> = large.iter().map(|x| x.as_slice()).collect();
    let small: Vec<_> = (20..=54)
        .flat_map(|i| [[2f64.powi(-i)], [-2f64.powi(-i)]])
        .collect();
    let small: Vec<_> = small.iter().map(|x| x.as_slice()).collect();
    let roots = c.sqrt(&(&x + 1)).unwrap() - c.sqrt(&x).unwrap();
    let cosine = (c.one() - x.cos()) / x.powi(2);
    let log = (&x + 1).log();
    verify(
        "sqrt(x+1)-sqrt(x)",
        inputs,
        &roots,
        &large,
        Rewrite::ConjugateSquareRoots,
    );
    verify(
        "(1-cos(x))/x^2",
        inputs,
        &cosine,
        &small,
        Rewrite::CosineHalfAngle,
    );
    // Mix powers of two with an off-grid mantissa: powers alone often
    // make 1+x exact and miss most of the rounding regime.
    let log_samples: Vec<_> = (20..=54)
        .flat_map(|i| [1.0, 1.375, -1.0, -1.375].map(|m| [m * 2f64.powi(-i)]))
        .collect();
    let log_samples: Vec<_> = log_samples.iter().map(|x| x.as_slice()).collect();
    verify("log(1+x)", inputs, &log, &log_samples, Rewrite::Log1p);
    let (a, b, d) = (c.symbol("a"), c.symbol("b"), c.symbol("c"));
    let discriminant = b.powi(2) - c.integer(4) * &a * &d;
    let root = (c.sqrt(&discriminant).unwrap() - &b) / (c.integer(2) * &a);
    let quadratic: Vec<_> = (18..=46).map(|i| [1.25, 2f64.powi(i), 0.75]).collect();
    let quadratic: Vec<_> = quadratic.iter().map(|x| x.as_slice()).collect();
    verify(
        "quadratic small root",
        &[a, b, d],
        &root,
        &quadratic,
        Rewrite::PositiveQuadraticConjugate,
    );
}

#[test]
fn abstains_on_domain_holes_or_missing_improvement() {
    let c = Context::new();
    let x = c.symbol("x");
    let inputs = std::slice::from_ref(&x);
    let cosine = (c.one() - x.cos()) / x.powi(2);
    let plan = optimize(inputs, &cosine, &[&[0.0], &[1e-9]]).unwrap();
    assert_eq!(plan.report.before.unresolved, 1);
    assert_eq!(plan.report.rewrite, None);
    let no_improvement = optimize(inputs, &(&x + 1), &[&[1.0]]).unwrap();
    assert_eq!(no_improvement.report.after.mean_bits, Some(0.0));
    assert_eq!(no_improvement.report.rewrite, None);
    assert!(measure(inputs, &x, &[&[f64::INFINITY]]).is_err());
    assert!(measure(inputs, &x, &[]).is_err());
    let (a, b, d) = (c.symbol("a"), c.symbol("b"), c.symbol("c"));
    let root = (c.sqrt(&(b.powi(2) - c.integer(4) * &a * &d)).unwrap() - &b) / (c.integer(2) * &a);
    let mixed = optimize(&[a, b, d], &root, &[&[1., -1e9, 1.], &[1., 1e9, 1.]]).unwrap();
    assert_eq!(mixed.report.rewrite, None);
}
