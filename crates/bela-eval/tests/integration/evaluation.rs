use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};
use bela_core::{Context, Error, Expr, Special, hash::ExprMap, subs::xreplace};
use bela_eval::{Complex64, Instruction, JacobianProgram, Literal, Program, Scratch, TILE_WIDTH};

#[track_caller]
fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() <= 2e-12 * want.abs().max(1.0),
        "{got} != {want}"
    );
}

fn batch<T: bela_eval::Scalar>(p: &Program, n: usize, xs: &[&[T]]) -> Vec<Vec<T>> {
    let mut out = vec![vec![T::default(); n]; p.output_registers().len()];
    let mut slices: Vec<_> = out.iter_mut().map(Vec::as_mut_slice).collect();
    p.evaluate_batch_into(n, xs, &mut slices, &mut Scratch::default())
        .unwrap();
    out
}

fn poly(c: &Context, x: &Expr, y: &Expr, coeff: &[i64; 4]) -> [Expr; 2] {
    let [a, b, d, e] = coeff.map(|v| c.int(v));
    let u = x + y;
    [&a * u.powi(3) + &b * x * y + &d, &e * &u + y.powi(2)]
}

proptest! {
    #![proptest_config(Config { cases: 96, rng_seed: RngSeed::Fixed(0xc05e2026), ..Config::default() })]

    #[test]
    fn real_rational_residual_and_symbolic_jacobian_match_exact_substitution(
        coeff in prop::array::uniform4(-4i64..5),
        points in prop::collection::vec((-10i64..11, -10i64..11, 1i64..7, 1i64..7), 1..=130),
    ) {
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let [a, b, _, e] = coeff.map(|v| c.int(v));
        let u = &x + &y;
        let du = c.int(3) * a * u.powi(2);
        let rows = vec![vec![&du + &b * &y, &du + &b * &x], vec![e.clone(), &e + c.int(2) * &y]];
        let mut residuals = poly(&c, &x, &y, &coeff);
        // Include a negative integer power and a nonintegral literal.
        let denom = c.int(1) + x.powi(2);
        let half = c.rational(1, 2).unwrap();
        residuals[0] = &residuals[0] + &half * denom.powi(-1);
        let mut rows = rows;
        rows[0][0] = &rows[0][0] - &x * denom.powi(-2);
        let inputs = [x.clone(), y.clone()];
        let given = JacobianProgram::from_symbolic(&inputs, &residuals, &rows).unwrap();
        let derived = JacobianProgram::compile(&inputs, &residuals).unwrap();
        assert_eq!(given.shape(), (2, 2));
        let roots: Vec<_> = residuals.iter().chain(rows.iter().flatten()).cloned().collect();
        let xf: Vec<_> = points.iter().map(|&(a, _, b, _)| a as f64 / b as f64).collect();
        let yf: Vec<_> = points.iter().map(|&(_, a, _, b)| a as f64 / b as f64).collect();
        let batched = batch(given.program(), points.len(), &[&xf, &yf]);
        for (i, &(a, b, d, e)) in points.iter().enumerate() {
            let values: ExprMap<_> = [(x.clone(), c.rational(a, d).unwrap()), (y.clone(), c.rational(b, e).unwrap())].into_iter().collect();
            let want = xreplace(&roots, &values).unwrap();
            let scalar = given.program().evaluate(&[xf[i], yf[i]]).unwrap();
            let auto = derived.program().evaluate(&[xf[i], yf[i]]).unwrap();
            for (j, expr) in want.iter().enumerate() {
                let exact = expr.as_number().filter(|n| n.is_exact()).unwrap().to_f64();
                close(auto[j], exact);
                close(scalar[j], exact);
                close(batched[j][i], exact);
            }
        }
    }

    #[test]
    fn complex_program_matches_exact_gaussian_integer_polynomial(
        coeff in prop::array::uniform4(-4i64..5),
        points in prop::collection::vec(prop::array::uniform4(-8i64..9), 1..=130),
    ) {
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let mut outputs = poly(&c, &x, &y, &coeff);
        outputs[0] = &outputs[0] + c.special(Special::ImaginaryUnit) * &y;
        let prg = Program::compile(&[x, y], &outputs).unwrap();
        assert!(prg.requires_complex());
        assert!(prg.evaluate(&[1.0, 2.0]).is_err());
        let xf: Vec<_> = points.iter().map(|p| Complex64::new(p[0] as f64, p[1] as f64)).collect();
        let yf: Vec<_> = points.iter().map(|p| Complex64::new(p[2] as f64, p[3] as f64)).collect();
        let batched = batch(&prg, points.len(), &[&xf, &yf]);
        for (i, &[xr, xi, yr, yi]) in points.iter().enumerate() {
            let [a, b, d, e] = coeff;
            let (ur, ui) = (xr + yr, xi + yi);
            let exact = [
                (a * (ur*ur*ur - 3*ur*ui*ui) + b * (xr*yr - xi*yi) + d - yi,
                 a * (3*ur*ur*ui - ui*ui*ui) + b * (xr*yi + xi*yr) + yr),
                (e * ur + yr*yr - yi*yi, e * ui + 2*yr*yi),
            ];
            let scalar = prg.evaluate(&[xf[i], yf[i]]).unwrap();
            for (j, &(re, im)) in exact.iter().enumerate() {
                assert_eq!(scalar[j], Complex64::new(re as f64, im as f64));
                assert_eq!(batched[j][i], scalar[j]);
            }
        }
    }
}

#[test]
fn cse_and_register_dominance_across_residuals_and_derivatives() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let u = &x + &y;
    let derivative = u.cos();
    let p = JacobianProgram::from_symbolic(
        &[x, y],
        &[u.sin()],
        &[vec![derivative.clone(), derivative]],
    )
    .unwrap();
    let p = p.program();
    assert_eq!(p.instructions().len(), 3);
    assert_eq!(p.register_count(), 5);
    assert_eq!(p.output_registers(), &[3, 4, 4]);
    assert!(matches!(
        p.instructions()[0],
        Instruction::Add(0, 1) | Instruction::Add(1, 0)
    ));
    assert_eq!(
        p.instructions()[1],
        Instruction::Unary(bela_eval::Unary::Sin, 2)
    );
    assert_eq!(
        p.instructions()[2],
        Instruction::Unary(bela_eval::Unary::Cos, 2)
    );
    assert_eq!(
        p.evaluate(&[2.0, 3.0]).unwrap(),
        [5.0f64.sin(), 5.0f64.cos(), 5.0f64.cos()]
    );
    assert!(std::mem::size_of::<Instruction>() <= 12);
}

#[test]
fn constants_branch_behavior_and_all_elementary_opcodes() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let outputs = [
        x.sin(),
        x.cos(),
        x.tan(),
        x.sinh(),
        x.cosh(),
        x.tanh(),
        x.exp(),
        x.log(),
        x.sqrt(),
        x.pow(&y),
        x.powi(-2),
        c.special(Special::Pi),
        c.rational(1, 3).unwrap(),
    ];
    let p = Program::compile(&[x, y], &outputs).unwrap();
    assert!(
        p.literals().iter().any(
            |l| matches!(l, Literal::Number(n) if n.as_fraction() == Some((1.into(), 3.into())))
        )
    );
    let x = 0.75_f64;
    let expected = [
        x.sin(),
        x.cos(),
        x.tan(),
        x.sinh(),
        x.cosh(),
        x.tanh(),
        x.exp(),
        x.ln(),
        x.sqrt(),
        x.powf(0.3),
        x.powi(-2),
        std::f64::consts::PI,
        1.0 / 3.0,
    ];
    for (got, want) in p.evaluate(&[x, 0.3]).unwrap().into_iter().zip(expected) {
        close(got, want);
    }
    let real = p.evaluate(&[-4.0, 0.5]).unwrap();
    assert!(real[7..10].iter().all(|v| v.is_nan()));
    let z = Complex64::new(-4.0, 0.0);
    let a = Complex64::new(0.5, 0.25);
    let complex = p.evaluate(&[z, a]).unwrap();
    let expected = [
        z.sin(),
        z.cos(),
        z.tan(),
        z.sinh(),
        z.cosh(),
        z.tanh(),
        z.exp(),
        Complex64::new(4.0f64.ln(), std::f64::consts::PI),
        Complex64::new(0.0, 2.0),
        (a * z.ln()).exp(),
        Complex64::new(0.0625, 0.0),
    ];
    let cols = batch(&p, 1, &[&[z], &[a]]);
    for (i, want) in expected.into_iter().enumerate() {
        for got in [complex[i], cols[i][0]] {
            close(got.re, want.re);
            close(got.im, want.im);
        }
    }
}

#[test]
fn shape_errors_zero_dimensions_and_tile_edges() {
    let c = Context::new();
    let x = c.symbol("x");
    let p = Program::compile(std::slice::from_ref(&x), &[x.clone(), x.sin()]).unwrap();
    let mut scratch = Scratch::default();
    let mut out = [99.0, 99.0];
    assert!(p.evaluate_into::<f64>(&[], &mut out, &mut scratch).is_err());
    assert_eq!(out, [99.0, 99.0]);
    assert!(
        p.evaluate_into(&[1.0], &mut out[..1], &mut scratch)
            .is_err()
    );
    let mut second = [9.0; 2];
    assert!(
        p.evaluate_batch_into(
            2,
            &[&[1.0, 2.0, 3.0]],
            &mut [&mut out, &mut second],
            &mut scratch
        )
        .is_err()
    );
    assert_eq!(out, [99.0, 99.0]);
    assert!(
        p.evaluate_batch_into(
            2,
            &[&[1.0, 2.0]],
            &mut [&mut out, &mut second[..1]],
            &mut scratch
        )
        .is_err()
    );
    for n in [TILE_WIDTH + 1, 0, TILE_WIDTH, 2 * TILE_WIDTH + 7, 1] {
        let input: Vec<_> = (0..n).map(|j| j as f64 / 10.0).collect();
        let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
        p.evaluate_batch_into(n, &[&input], &mut [&mut a, &mut b], &mut scratch)
            .unwrap();
        assert_eq!(a, input);
        for (v, x) in b.iter().zip(input) {
            close(*v, x.sin());
        }
        assert_eq!(p.evaluate_into(&[0.0], &mut out, &mut scratch), Ok(()));
        assert_eq!(out, [0.0, 0.0]);
    }
    let constants = JacobianProgram::compile(&[], &[c.int(7)]).unwrap();
    assert_eq!(constants.shape(), (1, 0));
    assert_eq!(batch::<f64>(constants.program(), 67, &[]), [vec![7.0; 67]]);
    let empty = JacobianProgram::compile(&[x], &[]).unwrap();
    assert_eq!(empty.shape(), (0, 1));
    assert!(batch(empty.program(), 2, &[&[1.0, 2.0]]).is_empty());
}

#[test]
fn malformed_compile_inputs_are_rejected() {
    let c = Context::new();
    let x = c.symbol("x");
    let other = Context::new().symbol("x");
    let xs = std::slice::from_ref(&x);
    assert!(matches!(
        Program::compile(xs, &[other]),
        Err(Error::ContextMismatch)
    ));
    assert!(Program::compile(&[x.clone(), x.clone()], xs).is_err());
    let nc = c
        .symbol_with("A", &[(bela_core::assume::Fact::Commutative, false)])
        .unwrap();
    assert!(Program::compile(std::slice::from_ref(&nc), std::slice::from_ref(&nc)).is_err());
    assert!(Program::compile(&[c.int(1)], xs).is_err());
    assert!(Program::compile(&[], xs).is_err());
    assert!(matches!(
        Program::compile(xs, &[x.abs()]),
        Err(Error::Unsupported(_))
    ));
    assert!(Program::compile(&[], &[c.special(Special::Infinity)]).is_err());
    assert!(JacobianProgram::from_symbolic(xs, xs, &[]).is_err());
    assert!(JacobianProgram::from_symbolic(xs, xs, &[vec![]]).is_err());
}

#[test]
fn flattened_products_share_a_binary_prefix_across_jacobian_columns() {
    use bela_eval::Instruction::Mul;
    let c = Context::new();
    let [x, y, z, w] = ["d", "c", "b", "a"].map(|name| c.symbol(name));
    let roots = [
        c.mul_unevaluated(vec![x.clone(), y.clone(), z.clone()])
            .unwrap(),
        c.mul_unevaluated(vec![x.clone(), y.clone(), w.clone()])
            .unwrap(),
    ];
    let p = Program::compile(&[x, y, z, w], &roots).unwrap();
    assert_eq!(p.instructions(), &[Mul(0, 1), Mul(4, 2), Mul(4, 3)]);
    assert_eq!(p.evaluate(&[2., 3., 5., 7.]).unwrap(), [30., 42.]);
}
