//! Subsystem-dependent regressions run with the supported installed engine.

mod bela_core_complex_tests {
    use bela_core::{Context, Expr, Func, Special};

    fn s(e: &Expr) -> String {
        e.to_string()
    }

    #[test]
    fn real_and_imaginary_parts() {
        bela_engine::install_all();
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let i = c.special(Special::ImaginaryUnit);
        let f = |func, e: &Expr| c.func(func, std::slice::from_ref(e)).unwrap();
        let z = &x + &i * &y;
        assert_eq!(
            s(&f(Func::Re, &f(Func::Exp, &z))),
            "exp(re(x) - im(y))*cos(re(y) + im(x))"
        );
        assert_eq!(s(&f(Func::Conjugate, &z)), "conjugate(x) - I*conjugate(y)");
        assert_eq!(s(&f(Func::Abs, &f(Func::Exp, &x))), "exp(re(x))");
        assert_eq!(s(&f(Func::Arg, &(c.one() + &i))), "pi/4");
        assert_eq!(s(&f(Func::Sign, &(&x * -2))), "-sign(x)");
        let (r, im) = c.as_real_imag_pub(&(&x + &i).powi(2)).unwrap();
        assert_eq!(s(&r), "-(im(x) + 1)**2 + re(x)**2");
        assert_eq!(s(&im), "2*(im(x) + 1)*re(x)");
    }

    #[test]
    fn expansion_and_factoring() {
        bela_engine::install_all();
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let e = c.expand(&((&x + &y).powi(2) * (&x - 1))).unwrap();
        assert_eq!(s(&e), "x**3 + 2*x**2*y - x**2 + x*y**2 - 2*x*y - y**2");
        let f = |func, e: &Expr| c.func(func, std::slice::from_ref(e)).unwrap();
        assert_eq!(
            s(&c.expand(&f(Func::Log, &(&x * 2))).unwrap()),
            "log(x) + log(2)"
        );
        assert_eq!(
            s(&c.expand(&f(Func::Exp, &(&x + &y))).unwrap()),
            "exp(x)*exp(y)"
        );
    }
}

mod bela_core_assumption_tests {
    use bela_core::assume::{Fact, ask};
    use bela_core::{Context, Func, Special};

    #[test]
    fn assumptions_drive_evaluation() {
        bela_engine::install_all();
        let c = Context::new();
        let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
        let n = c.symbol_with("n", &[(Fact::Integer, true)]).unwrap();
        let x = c.symbol("x");
        assert_ne!(p, c.symbol("p"));
        assert_eq!(c.sqrt(&p.powi(2)).unwrap(), p);
        assert_eq!(c.sqrt(&x.powi(2)).unwrap().to_string(), "sqrt(x**2)");
        assert_eq!(c.func(Func::Abs, std::slice::from_ref(&p)).unwrap(), p);
        let pi = c.special(Special::Pi);
        assert_eq!(c.func(Func::Sin, &[&n * &pi]).unwrap(), c.zero());
        assert_eq!(c.pow(&c.integer(-1), &(&n * 2)).unwrap(), c.one());
        assert_eq!(ask(&(&p + 1), Fact::Positive), Some(true));
        assert_eq!(ask(&(&p - 1), Fact::Positive), None);
        let w = c
            .symbol_with("w", &[(Fact::Positive, true), (Fact::Integer, true)])
            .unwrap();
        // w >= 1, so w - 1/3 > 0 (through _monotonic_sign).
        assert_eq!(
            ask(&(&w - c.rational(1, 3).unwrap()), Fact::Positive),
            Some(true)
        );
        assert!(
            c.symbol_with("q", &[(Fact::Positive, true), (Fact::Negative, true)])
                .is_err()
        );
    }
}

mod bela_core_boolean_tests {
    use bela_core::{Context, boolean_support::is_cnf};

    #[test]
    fn structural_cnf_with_logic_installed() {
        bela_engine::install_all();
        let c = Context::new();
        let a = c.symbol("a");
        let b = c.symbol("b");
        let d = c.symbol("d");
        let both = c.and_or(true, vec![b.clone(), d.clone()]).unwrap();
        let input = c.and_or(false, vec![a.clone(), both]).unwrap();
        let ab = c.and_or(false, vec![a.clone(), b]).unwrap();
        let ad = c.and_or(false, vec![a, d]).unwrap();
        let expected = c.and_or(true, vec![ab, ad]).unwrap();
        assert_eq!(c.boolean_cnf(&input).unwrap(), expected);
        assert!(is_cnf(&expected));
    }
}

mod bela_core_diff_tests {
    use bela_core::assume::Fact;
    use bela_core::diff::*;
    use bela_core::eval::evaluate;
    use bela_core::{Context, Expr, Func, Node};

    fn ctx() -> (Context, Expr, Expr) {
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        (c, x, y)
    }

    #[test]
    fn basic_rules() {
        bela_engine::install_all();
        let (c, x, y) = ctx();
        assert_eq!(diff(&x, &x).unwrap(), c.one());
        assert_eq!(diff(&y, &x).unwrap(), c.zero());
        assert_eq!(diff(&(&x * &y), &x).unwrap(), y);
        assert_eq!(diff(&x.powi(3), &x).unwrap(), 3 * x.powi(2));
        assert_eq!(diff(&x.sin(), &x).unwrap(), x.cos());
        assert_eq!(diff(&x.cos(), &x).unwrap(), -x.sin());
        assert_eq!(diff(&x.exp(), &x).unwrap(), x.exp());
        assert_eq!(diff(&x.log(), &x).unwrap(), 1 / &x);
        assert_eq!(
            diff(&(&x * &x).sin(), &x).unwrap(),
            2 * &x * x.powi(2).cos()
        );
        assert!(diff(&x, &(&x + 1)).is_err());
    }

    /// Central finite difference of `e` with respect to `var` at `point`.
    fn numeric_derivative(e: &Expr, var: &str, point: &[(&str, f64)]) -> f64 {
        let at = |h: f64| {
            let v = |name: &str| {
                point
                    .iter()
                    .find(|p| p.0 == name)
                    .map(|p| if p.0 == var { p.1 + h } else { p.1 })
            };
            evaluate(std::slice::from_ref(e), &|s| v(s.name())).unwrap()[0]
        };
        let h = 1e-6;
        (at(h) - at(-h)) / (2.0 * h)
    }

    #[test]
    fn matches_finite_differences() {
        bela_engine::install_all();
        // Real symbols: |x - 3| has no derivative over complex x.
        let c = Context::new();
        let real = |name| c.symbol_with(name, &[(Fact::Real, true)]).unwrap();
        let (x, y) = (real("x"), real("y"));
        let exprs = [
            (&x * &y).sin() * x.exp() + (&x / &y).tan(),
            x.pow(&y) + y.atan2(&x) + (&x * &x + 1).sqrt().log(),
            (&x * 0.3).asin() + (&y * 0.2).acos() + (&x - &y).atan(),
            x.sinh() * y.cosh() + (&x * &y).tanh() + (&x - 3).abs(),
        ];
        let point = [("x", 0.7), ("y", 1.3)];
        for e in &exprs {
            for v in [&x, &y] {
                let d = diff(e, v).unwrap();
                let got = evaluate(std::slice::from_ref(&d), &|s| {
                    point.iter().find(|p| p.0 == s.name()).map(|p| p.1)
                })
                .unwrap()[0];
                let Node::Symbol(sym) = v.node() else {
                    unreachable!()
                };
                let want = numeric_derivative(e, sym.name(), &point);
                assert!(
                    (got - want).abs() < 1e-5 * want.abs().max(1.0),
                    "d({e})/d{v}: got {got}, want {want}"
                );
            }
        }
    }

    /// |z - 3| is not complex differentiable, so its derivative keeps held
    /// parts, and evaluating those is refused rather than answered as if z
    /// were real.
    #[test]
    fn abs_of_a_complex_argument_has_no_fast_numeric_derivative() {
        bela_engine::install_all();
        let (_, x, _) = ctx();
        let d = diff(&(&x - 3).abs(), &x).unwrap();
        let got = evaluate(std::slice::from_ref(&d), &|_| Some(0.7));
        assert!(
            matches!(got, Err(bela_core::Error::Unsupported(_))),
            "{d}: {got:?}"
        );
    }

    #[test]
    fn asech_keeps_principal_roots_separate() {
        bela_engine::install_all();
        let (c, x, _) = ctx();
        let e = c.func(Func::Asech, std::slice::from_ref(&x)).unwrap();
        let inverse = c.pow(&(&x + 1), &c.integer(-1)).unwrap();
        let numerator = c.neg(&c.sqrt(&inverse).unwrap()).unwrap();
        let denominator = c
            .mul([x.clone(), c.sqrt(&c.sub(&c.one(), &x).unwrap()).unwrap()])
            .unwrap();
        let expected = c.div(&numerator, &denominator).unwrap();
        assert_eq!(diff(&e, &x).unwrap(), expected);
    }

    #[test]
    fn exponential_tree_stays_linear() {
        bela_engine::install_all();
        let (c, x, _) = ctx();
        let mut e = x.clone();
        for _ in 0..200 {
            e = (&e * &e + &e).sin();
        }
        let d = diff(&e, &x).unwrap();
        assert!(bela_core::stats::stats(&[d]).dag_nodes < 20_000);
        let _ = c;
    }
}

mod indexed_derivatives_and_higher_orders {
    use bela_core::assume::Fact;
    use bela_core::indexed::*;
    use bela_core::{Context, Expr};
    fn idx(c: &Context, name: &str, n: Option<Expr>) -> Expr {
        let mut args = vec![c.symbol_with(name, &[(Fact::Integer, true)]).unwrap()];
        args.extend(n);
        construct(c, Kind::Idx, args, vec![]).unwrap()
    }
    fn base(c: &Context, name: &str) -> Expr {
        construct(c, Kind::Base, vec![c.symbol(name)], vec![]).unwrap()
    }
    fn at(c: &Context, b: &Expr, indices: &[Expr]) -> Expr {
        let mut args = vec![b.clone()];
        args.extend_from_slice(indices);
        construct(c, Kind::Indexed, args, vec![]).unwrap()
    }

    #[test]
    fn indexed_derivatives_and_higher_orders() {
        bela_engine::install_all();
        let c = Context::new();
        let a = base(&c, "A");
        let (i, j, k, l) = (
            idx(&c, "i", None),
            idx(&c, "j", None),
            idx(&c, "k", None),
            idx(&c, "l", None),
        );
        let e = at(&c, &a, &[i.clone(), j.clone()]);
        let wrt = at(&c, &a, &[k.clone(), l.clone()]);
        let d = c
            .derivative(&e, &[(wrt.clone(), c.integer(1))], true)
            .unwrap();
        assert_eq!(
            d,
            c.mul([
                c.kronecker_delta(&i, &k, None).unwrap(),
                c.kronecker_delta(&j, &l, None).unwrap()
            ])
            .unwrap()
        );
        let p = c.pow(&e, &c.integer(3)).unwrap();
        let d2 = c.derivative(&p, &[(wrt, c.integer(2))], true).unwrap();
        assert_eq!(d2, c.mul([c.integer(6), e, d]).unwrap());
    }
}

mod bela_special_sinc_composition_master_tests {
    use bela_core::{Context, Func};

    #[test]
    fn composed_sinc_expands_in_the_requested_variable() {
        bela_engine::install_all();
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let e = c.func_(Func::Sinc, vec![c.pow_(&x, &c.int(2))]);
        let got = c.eval_nseries(&e, &x, &c.int(6), None, &c.zero()).unwrap();
        let expected = c.add_(vec![
            c.one(),
            c.mul_(vec![c.rational(-1, 6).unwrap(), c.pow_(&x, &c.int(4))]),
            c.order_x(&c.pow_(&x, &c.int(6)), &x).unwrap(),
        ]);
        assert_eq!(got, expected);
    }
}

mod bela_polytools_tests {
    use num_bigint::BigInt;
    use bela_core::Context;

    #[test]
    fn many_exponential_generators_stay_sparse() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let powers: Vec<_> = (1..=128).map(|n| c.pow_(&x, &c.int(n))).collect();
        let expected = c.mul_(
            powers
                .iter()
                .map(|p| c.func_(bela_core::Func::Exp, vec![p.clone()]))
                .collect(),
        );
        let input = c.func_(bela_core::Func::Exp, vec![c.add_(powers)]);
        let result = c.cancel(&input, &[]).unwrap();
        assert_eq!(result, expected);
    }

    #[test]
    fn exponents_past_machine_words_cancel_by_monomial_gcd() {
        bela_engine::install_all();
        bela_engine::install_all();
        // cancel((x**(2**64 + 1) + x)/x) = x**(2**64) + 1, and with
        // deflation, (x**(2*n) - 1)/(x**n - 1) = x**n + 1.
        let c = Context::new();
        let x = c.symbol("x");
        let n = c.integer(BigInt::from(2).pow(64u32) + 1);
        let xn = c.pow_(&x, &n);
        let r = c
            .cancel(&c.div_(&c.add_(vec![xn.clone(), x.clone()]), &x), &[])
            .unwrap();
        let x64 = c.pow_(&x, &c.integer(BigInt::from(2).pow(64u32)));
        assert_eq!(r, c.add_(vec![x64, c.int(1)]));
        let x2n = c.pow_(&x, &c.integer(2 * (BigInt::from(2).pow(64u32) + 1)));
        let f = c.div_(
            &c.add_(vec![x2n, c.int(-1)]),
            &c.add_(vec![xn.clone(), c.int(-1)]),
        );
        assert_eq!(c.cancel(&f, &[]).unwrap(), c.add_(vec![xn, c.int(1)]));
    }
}

mod roots_nonfinite {
    use bela_core::hash::ExprMap;
    use bela_core::*;
    use bela_polys::densebasic::Dmp;
    #[allow(unused_imports)]
    use bela_polytools::prelude::*;
    use bela_polytools::{poly::Poly, roots::*};

    fn coefficient_poly(c: &Context, coefficients: &[Expr]) -> Poly {
        let (dom, cs) = c.construct_domain(coefficients).unwrap();
        Poly {
            rep: Dmp::L(cs),
            gens: vec![c.symbol("x")],
            dom,
        }
    }

    #[test]
    fn ex_inference_and_actual_literal_heuristic_coexist() {
        bela_engine::install_all();
        let c = Context::new();
        for zeros in 0..=2 {
            let mut cs = vec![c.one(), c.one(), c.nan(), c.nan()];
            cs.extend(std::iter::repeat_n(c.zero(), zeros));
            let f = coefficient_poly(&c, &cs);
            assert!(f.dom.is_ex());
            let raw = c.roots_raw(&f, RootsOpts::default()).unwrap();
            assert_eq!(raw.literal_integers, vec![c.int(-1)]);
            assert_eq!(raw.result, vec![(c.int(-1), 1), (c.nan(), 2)]);
            assert_eq!(
                raw.zeros,
                if zeros == 0 {
                    vec![]
                } else {
                    vec![(c.zero(), zeros)]
                }
            );
            assert_eq!(c.poly_all_coeffs(&f).unwrap(), cs);
            assert!(f.dom.is_ex());
        }
    }

    #[test]
    fn cancelled_nonfinite_content_keeps_linear_factor_root_provenance() {
        bela_engine::install_all();
        let c = Context::new();
        let f = coefficient_poly(&c, &[c.nan(), c.nan(), c.nan(), c.nan()]);
        assert!(f.dom.is_ex());
        let raw = c.roots_raw(&f, RootsOpts::default()).unwrap();
        assert!(raw.literal_integers.is_empty());
        assert_eq!(raw.result.len(), 3);
        for root in [c.int(-1), c.imaginary_unit(), c.neg_(&c.imaginary_unit())] {
            assert!(raw.result.contains(&(root.clone(), 1)));
            let residual = c.add_(vec![
                c.pow_(&root, &c.int(3)),
                c.pow_(&root, &c.int(2)),
                root,
                c.one(),
            ]);
            assert!(c.expand(&residual).unwrap().is_zero());
        }
    }

    #[test]
    fn quadratic_fast_path_retains_its_factored_center() {
        bela_engine::install_all();
        let c = Context::new();
        let y = c.symbol("y");
        let square = c.pow_(&y, &c.int(2));
        let f = coefficient_poly(
            &c,
            &[c.one(), c.sub_(&c.one(), &square), c.sub_(&c.oo(), &square)],
        );
        let center = c.mul_(vec![
            c.rational(1, 2).unwrap(),
            c.sub_(&y, &c.one()),
            c.add_(vec![y.clone(), c.one()]),
        ]);
        let discriminant = c.add_(vec![
            c.pow_(&y, &c.int(4)),
            c.mul_(vec![c.int(2), square]),
            c.neg_(&c.oo()),
        ]);
        let offset = c.div_(&c.sqrt(&discriminant).unwrap(), &c.int(2));
        let raw = c.roots_raw(&f, RootsOpts::default()).unwrap();
        assert!(raw.literal_integers.is_empty());
        assert_eq!(raw.result.len(), 2);
        for root in [c.sub_(&center, &offset), c.add_(vec![center, offset])] {
            assert!(raw.result.contains(&(root, 1)));
        }
    }

    #[test]
    fn formal_lift_respects_the_sign_relation_between_infinities() {
        bela_engine::install_all();
        let c = Context::new();
        // x^3 - x^2 + oo*x - oo formally factors as (x-1)*(x^2+oo).
        let cs = [c.one(), c.int(-1), c.oo(), c.neg_(&c.oo())];
        let f = coefficient_poly(&c, &cs);
        let raw = c.roots_raw(&f, RootsOpts::default()).unwrap();
        assert_eq!(raw.literal_integers, vec![c.one()]);
        assert_eq!(raw.result[0], (c.one(), 1));
        assert_eq!(raw.result.iter().map(|(_, n)| n).sum::<usize>(), 3);
        assert!(f.dom.is_ex());
        assert_eq!(c.poly_all_coeffs(&f).unwrap(), cs);
    }

    #[test]
    fn finite_coefficients_never_enter_the_nonfinite_path() {
        bela_engine::install_all();
        let c = Context::new();
        let t = c.symbol("t");
        let f = coefficient_poly(&c, &[c.one(), c.one(), t.clone(), t]);
        assert!(
            c.roots_formal_nonfinite(&f, RootsOpts::default(), false)
                .unwrap()
                .is_none()
        );
        assert_eq!(c.poly_degree(&f, 0).unwrap(), 3);
    }

    #[test]
    fn cubic_monic_normalization_precedes_expression_specialization() {
        bela_engine::install_all();
        let c = Context::new();
        let y = c.symbol("y");
        let coefficient = c.symbol("coefficient");
        let e = c.special(bela_core::Special::E);
        let f = coefficient_poly(
            &c,
            &[
                e.clone(),
                y.clone(),
                c.add_(vec![
                    coefficient.clone(),
                    c.mul_(vec![c.int(3), e.clone(), y]),
                    c.mul_(vec![c.int(-4), e]),
                    c.int(-1),
                ]),
                c.one(),
            ],
        );
        let f = c.poly_to_field(&f).unwrap();
        let back = ExprMap::from_iter([(coefficient, c.oo())]);
        let normalized = c.poly_monic(&f).unwrap();
        let expected = c
            .specialize_root_coefficients(&normalized, Some(&back))
            .unwrap();
        let expected_roots = c
            .roots_cubic_monic_coefficients(&c.poly_all_coeffs(&expected).unwrap())
            .unwrap();
        let actual = c
            .try_heuristics_specialized(&f, RootsOpts::default(), Some(&back))
            .unwrap();
        assert_eq!(
            actual,
            expected_roots
                .into_iter()
                .map(|root| (root, false))
                .collect::<Vec<_>>()
        );
    }
}

mod binomial_perfect_power_and_nested_branch_are_different {
    use bela_core::build::expand::Hints;
    use bela_core::*;
    use bela_polytools::{poly::Poly, prelude::*};
    fn binomial(c: &Context, n: i64, base: &Expr) -> Poly {
        let t = c.symbol("t");
        let expression = c.py_sub(&c.o_pow_i(&t, n).unwrap(), base).unwrap();
        c.poly_new_opt(&expression, std::slice::from_ref(&t), None, false)
            .unwrap()
    }
    #[test]
    fn binomial_perfect_power_and_nested_branch_are_different() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let cube = c.o_pow_i(&x, 3).unwrap();
        let (alpha, minus) = c.binomial_alpha(&cube, 3).unwrap();
        assert_eq!(alpha, x);
        assert!(!minus);
        let nested = c.pow_(&c.o_pow_i(&x, 2).unwrap(), &c.half());
        let roots = c.roots_binomial(&binomial(&c, 3, &nested)).unwrap();
        for value in [-2, -1, 1, 2] {
            let base = c.subs(&nested, &x, &c.int(value)).unwrap();
            for root in &roots {
                let root = c.subs(root, &x, &c.int(value)).unwrap();
                let residual = c.py_sub(&c.o_pow_i(&root, 3).unwrap(), &base).unwrap();
                assert!(c.expand_with(&residual, &Hints::default()).is_zero());
            }
        }
    }
}

mod finite_coefficient_specializations_certify_the_rational_identity {
    use bela_core::Context;
    use bela_polytools::prelude::*;

    #[test]
    fn finite_coefficient_specializations_certify_the_rational_identity() {
        bela_engine::install_all();
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for coefficient in [-7, -2, 2, 3, 11] {
            let numerator = c.add_(vec![c.pow_(&x, &c.int(2)), c.int(coefficient)]);
            let denominator = c.sub_(&c.int(2), &x);
            let original = c.div_(&numerator, &denominator);
            for full in [false, true] {
                let result = c.apart(&original, Some(&x), full).unwrap();
                assert!(
                    c.cancel(&c.sub_(&result, &original), &[])
                        .unwrap()
                        .is_zero()
                );
            }
        }
    }
}

mod symbolic_domain_determinant_matches_expression_path {
    use bela_core::{Context, Expr};
    use bela_matrix::{DetMethod, Matrix, NativeElimination, ZeroTest, prelude::*};
    fn linear(c: &Context, rows: usize, cols: usize) -> Matrix {
        let vars = [c.symbol("x"), c.symbol("y"), c.symbol("z")];
        let mut seed = 21_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 32) % 5) as i64 - 2
        };
        let data = (0..rows * cols)
            .map(|_| {
                let mut terms = vec![c.integer(next())];
                for v in &vars {
                    terms.push(c.op_mul(&c.integer(next()), v));
                }
                c.add(terms).unwrap()
            })
            .collect();
        Matrix::new(rows, cols, data)
    }
    fn old_det(c: &Context, m: &Matrix) -> Expr {
        c.matrix_det_with(
            m,
            DetMethod::Bareiss,
            &mut NativeElimination {
                context: c,
                zero: ZeroTest::ExpandMul,
            },
        )
        .unwrap()
    }
    fn check_det(c: &Context, m: &Matrix) {
        let expected = old_det(c, m);
        assert_eq!(c.matrix_det_polynomial(m).unwrap().unwrap(), expected);
        assert_eq!(c.matrix_det(m, DetMethod::Bareiss).unwrap(), expected);
    }

    #[test]
    fn symbolic_domain_determinant_matches_expression_path() {
        bela_engine::install_all();
        bela_polytools::install();
        let c = Context::new();
        let m = linear(&c, 4, 4);
        check_det(&c, &m);
        let x = c.symbol("x");
        let rational = Matrix::new(
            4,
            4,
            m.data
                .iter()
                .enumerate()
                .map(|(i, e)| c.op_div(e, &c.op_add(&x, &c.integer((i / 4 + 1) as i64))))
                .collect(),
        );
        check_det(&c, &rational);
        let mut blocks = Matrix::new(6, 6, vec![c.zero(); 36]);
        for i in 0..4 {
            for j in 0..4 {
                blocks.data[i * 6 + j] = m.get(i, j).clone();
            }
        }
        blocks.data[4 * 6 + 4] = c.op_add(&x, &c.one());
        blocks.data[5 * 6 + 5] = c.op_add(&x, &c.integer(2));
        check_det(&c, &blocks);
    }
}

mod original_master_derivatives_30111 {
    use bela_core::function::FunctionHead;
    use bela_core::*;
    use bela_parsing::mathematica::parse_expr;
    #[test]
    fn original_master_derivatives_30111() {
        bela_engine::install_all();
        let c = Context::global();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let f = FunctionHead::undefined("f", &[]).unwrap();
        let g = FunctionHead::undefined("g", &[]).unwrap();
        let fx = c.apply(&f, std::slice::from_ref(&x)).unwrap();
        let gx = c.apply(&g, std::slice::from_ref(&x)).unwrap();
        let gy = c.apply(&g, std::slice::from_ref(&y)).unwrap();
        let dx = |e: &Expr, n| c.derivative(e, &[(x.clone(), c.integer(n))], true).unwrap();
        for (text, expected) in [
            ("f'[x]", dx(&fx, 1)),
            ("f''[x]", dx(&fx, 2)),
            ("f'[x]*g[x]", c.mul([dx(&fx, 1), gx]).unwrap()),
            (
                "2 f''[x] + g'[y]",
                c.add([
                    c.mul([c.integer(2), dx(&fx, 2)]).unwrap(),
                    c.derivative(&gy, &[(y.clone(), c.one())], true).unwrap(),
                ])
                .unwrap(),
            ),
            ("Derivative[1][f][x]", dx(&fx, 1)),
            (
                "Sin'[x]",
                c.func(Func::Cos, std::slice::from_ref(&x)).unwrap(),
            ),
        ] {
            assert_eq!(parse_expr(c, text).unwrap(), expected, "{text}");
        }
        let fxy = c.apply(&f, &[x.clone(), y.clone()]).unwrap();
        for (text, n) in [
            ("Derivative[1,1][f][x,y]", 1),
            ("Derivative[2,1][f][x,y]", 2),
        ] {
            assert_eq!(
                parse_expr(c, text).unwrap(),
                c.derivative(
                    &fxy,
                    &[(x.clone(), c.integer(n)), (y.clone(), c.one())],
                    true
                )
                .unwrap()
            );
        }
        let e = parse_expr(c, "f'[2 x]").unwrap();
        assert!(matches!(
            e.node(),
            bela_core::Node::Compound(Compound::Subs, _)
        ));
        let f2x = c
            .apply(&f, &[c.mul([c.integer(2), x.clone()]).unwrap()])
            .unwrap();
        assert_eq!(
            c.doit(&e).unwrap(),
            c.div(&dx(&f2x, 1), &c.integer(2)).unwrap()
        );
        let bare = parse_expr(c, "f'").unwrap();
        assert!(matches!(
            bare.node(),
            bela_core::Node::Compound(Compound::Lambda, _)
        ));
        assert_eq!(c.lambda_call1(&bare, &x).unwrap(), dx(&fx, 1));
    }
}

mod native_not_and_or_truth_tables_and_factorials {
    use bela_core::*;
    use bela_parsing::mathematica::{Fail, Tok};
    use bela_parsing::mathematica::{parse_expr, to_expr};

    #[test]
    fn native_not_and_or_truth_tables_and_factorials() {
        bela_engine::install_all();
        let context = Context::new();
        let literal = |value| if value { "True" } else { "False" };
        for mask in 0..16 {
            let a = mask & 1 != 0;
            let b = mask & 2 != 0;
            let c = mask & 4 != 0;
            let d = mask & 8 != 0;
            let source = format!(
                "!({} && {}) || {} && !{}",
                literal(a),
                literal(b),
                literal(c),
                literal(d)
            );
            assert_eq!(
                parse_expr(&context, &source).unwrap(),
                context.boolean(!(a && b) || (c && !d))
            );
        }
        assert_eq!(parse_expr(&context, "4!3!").unwrap(), context.integer(144));
        assert_eq!(parse_expr(&context, "!0!").unwrap(), context.boolean(false));
        assert_eq!(parse_expr(&context, "- -x").unwrap(), context.symbol("x"));
        // Both reference versions reject empty source enclosures. Direct
        // full-form conversion still supports Boolean lattice identities.
        for (name, identity) in [("And", true), ("Or", false)] {
            assert_eq!(
                to_expr(&context, &Tok::L(vec![Tok::S(name.into())])).unwrap(),
                context.boolean(identity)
            );
            assert!(matches!(
                parse_expr(&context, &format!("{name}[]")),
                Err(Fail::Syntax(_))
            ));
        }
    }
}

/// The kernel retains private arithmetic memo assertions on elementary DAGs;
/// Lambert W's numerical payload is now owned by special and tested installed.
#[test]
fn lambertw_precisions_match_the_owner_without_precision_history() {
    use bela_core::{Context, Func};
    bela_engine::install_all();
    let c = Context::new();
    let points = [
        c.rational(1, 10).unwrap(),
        c.rational(-1, 10).unwrap(),
        c.add_(vec![c.one(), c.imaginary_unit()]),
    ];
    for point in points {
        for branch in [-1, 0, 1] {
            let args = vec![point.clone(), c.int(branch)];
            let w = c.func_(Func::LambertW, args.clone());
            for prec in [14, 53, 113, 14] {
                let expected = bela_special::payload_evalf(&c, Func::LambertW, &args, prec)
                    .expect("special owns Lambert W")
                    .expect("finite Lambert W");
                assert_eq!(c.eval_evalf_at(&w, prec), Some(expected));
                assert!(c.evalf_complex(&w, prec).is_some());
            }
        }
    }
}

mod indexed_printing_installed {
    use bela_core::indexed::{Kind, construct};
    use bela_core::{Context, Expr, assume::Fact};
    use bela_code_printing::code::{Class, CodePrinter, CodeSettings, PrintError};
    fn idx(c: &Context, name: &str, n: i64) -> Expr {
        construct(
            c,
            Kind::Idx,
            vec![
                c.symbol_with(name, &[(Fact::Integer, true)]).unwrap(),
                c.int(n),
            ],
            vec![],
        )
        .unwrap()
    }
    fn base(c: &Context, name: &str) -> Expr {
        construct(c, Kind::Base, vec![c.symbol(name)], vec![]).unwrap()
    }
    fn at(c: &Context, b: &Expr, indices: &[Expr]) -> Expr {
        construct(
            c,
            Kind::Indexed,
            std::iter::once(b.clone())
                .chain(indices.iter().cloned())
                .collect(),
            vec![],
        )
        .unwrap()
    }
    #[test]
    fn indexed_codegen_native_matrix_vector() {
        bela_engine::install_all();
        let c = Context::new();
        let i = idx(&c, "i", 2);
        let j = idx(&c, "j", 3);
        let a = at(&c, &base(&c, "A"), &[i.clone(), j.clone()]);
        let x = at(&c, &base(&c, "x"), &[j]);
        let y = at(&c, &base(&c, "y"), &[i]);
        let e = c.mul([a, x]).unwrap();
        let mut p = CodePrinter::with_defaults(Class::C99);
        let code = p.doprint_loops(&e, Some(&y)).unwrap();
        assert_eq!(
            p.format_lines(&code).unwrap(),
            "for (int i=0; i<2; i++){\n   y[i] = 0;\n}\nfor (int i=0; i<2; i++){\n   for (int j=0; j<3; j++){\n      y[i] = A[3*i + j]*x[j] + y[i];\n   }\n}"
        );
        let expected = p.format_lines(&code).unwrap();
        let rhs = bela_code_printing::code::Item::Expr(e.clone());
        let lhs = bela_code_printing::code::Item::Expr(y.clone());
        assert_eq!(p.doprint(&rhs, Some(&lhs)).unwrap(), expected);
        let assignment = bela_code_printing::code::Item::Assign(Box::new(lhs), Box::new(rhs));
        assert_eq!(p.doprint(&assignment, None).unwrap(), expected);
        let mut settings = CodeSettings::default();
        settings.contract = false;
        let mut p = CodePrinter::new(Class::C99, settings);
        assert_eq!(
            p.doprint(&assignment, None).unwrap(),
            "y[i] = A[3*i + j]*x[j];"
        );
        let mut p = CodePrinter::with_defaults(Class::Fortran);
        let code = p.doprint_loops(&e, Some(&y)).unwrap();
        assert_eq!(
            code,
            "do i = 1, 2\ny(i) = 0\nend do\ndo i = 1, 2\ndo j = 1, 3\ny(i) = A(i, j)*x(j) + y(i)\nend do\nend do"
        );
    }
    #[test]
    fn indexed_codegen_conformance_alias_nested_refusals() {
        bela_engine::install_all();
        let c = Context::new();
        let i = idx(&c, "i", 2);
        let j = idx(&c, "j", 3);
        let a = base(&c, "A");
        let b = base(&c, "B");
        let ai = at(&c, &a, std::slice::from_ref(&i));
        let bj = at(&c, &b, std::slice::from_ref(&j));
        let mut p = CodePrinter::with_defaults(Class::C99);
        assert!(matches!(
            p.doprint_loops(&bj, Some(&ai)),
            Err(PrintError::Value(_))
        ));
        let aj = at(&c, &a, std::slice::from_ref(&j));
        let e = c.mul([ai.clone(), aj.clone(), bj]).unwrap();
        assert!(matches!(
            p.doprint_loops(&e, Some(&ai)),
            Err(PrintError::Value(_))
        ));
        let bi = at(&c, &b, std::slice::from_ref(&i));
        let ajj = at(&c, &a, &[j.clone(), j]);
        let e = c.mul([ai, bi, ajj]).unwrap();
        assert!(matches!(
            p.doprint_loops(&e, Some(&c.symbol("s"))),
            Err(PrintError::NotImplemented(_))
        ));
    }
}
