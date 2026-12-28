use super::*;
use bela_polytools::poly::expr_to_coef;

#[test]
fn exact_sparse_conversion_matches_full_expansion_and_term_collection() {
    use std::collections::BTreeMap;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let gens: Vec<_> = ["x", "y", "a", "b"]
        .into_iter()
        .map(|s| c.symbol(s))
        .collect();
    let mut state = 491_u64;
    let zero = c.int(0);
    for trial in 0..24 {
        let mut polys = vec![];
        for _ in 0..2 {
            let mut terms = vec![];
            for _ in 0..5 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let mut factors = vec![
                    c.rational(
                        ((state >> 16) % 15) as i64 - 7,
                        ((state >> 8) % 7) as i64 + 1,
                    )
                    .unwrap(),
                ];
                for (i, g) in gens.iter().enumerate() {
                    factors.push(c.pow_(g, &c.int(((state >> (i * 3)) % 3) as i64)));
                }
                terms.push(c.mul_(factors));
            }
            polys.push(c.add_(terms));
        }
        let raw = match trial % 3 {
            0 => c.mul_(polys),
            1 => c.pow_(&polys[0], &c.int(2)),
            _ => c.add_(polys),
        };
        let direct: BTreeMap<_, _> = c
            .heurisch_exact_numer(&raw, &gens)
            .unwrap()
            .into_iter()
            .collect();
        let expanded = c.expand(&raw).unwrap();
        let expected: BTreeMap<_, _> = c
            .parallel_dict_if_gens_dense(&[expanded], &gens)
            .unwrap()
            .pop()
            .unwrap()
            .into_iter()
            .filter(|(_, v)| *v != zero)
            .map(|(m, v)| (occurring(&monom_usize(&m)), v))
            .collect();
        assert_eq!(direct, expected);
    }
    assert!(c.heurisch_exact_numer(&zero, &gens).unwrap().is_empty());
}

#[test]
fn direct_conversion_declines_inexact_symbolic_and_nonpolynomial_coefficients() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let y = c.symbol("y");
    for raw in [
        c.float(0.5),
        y.clone(),
        c.mf(crate::Func::Sin, &x),
        c.pow_(&x, &c.int(-1)),
        c.pow_(&x, &c.rational(1, 2).unwrap()),
        c.pow_(&x, &y),
    ] {
        assert!(
            c.heurisch_exact_numer(&raw, std::slice::from_ref(&x))
                .is_none(),
            "{raw}"
        );
    }
    let nc = c
        .symbol_with("A", &[(crate::assume::Fact::Commutative, false)])
        .unwrap();
    assert!(
        c.heurisch_exact_numer(&nc, std::slice::from_ref(&nc))
            .is_none()
    );
    // Composite/numeric generators retain the original parser's rules.
    let sin = c.mf(crate::Func::Sin, &x);
    assert!(
        c.heurisch_exact_numer(&c.pow_(&sin, &c.int(2)), std::slice::from_ref(&sin))
            .is_none()
    );
    assert!(c.heurisch_exact_numer(&c.int(2), &[c.int(2)]).is_none());
    assert!(
        c.heurisch_exact_numer(&x, &[x.clone(), x.clone()])
            .is_none()
    );
    let a = c.symbol("a");
    let raw = c.mul_(vec![
        c.add_(vec![a.clone(), c.int(-1)]),
        c.pow_(&sin, &c.int(2)),
    ]);
    assert_eq!(
        c.heurisch_linsys(&raw, &[sin], std::slice::from_ref(&a))
            .unwrap(),
        Some(vec![(a, c.int(1))])
    );
}

#[test]
fn parametric_sparse_conversion_matches_full_expansion_and_term_collection() {
    use std::collections::BTreeMap;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let gens: Vec<_> = ["x", "a", "b"].into_iter().map(|s| c.symbol(s)).collect();
    let params: Vec<_> = ["y", "z", "n"].into_iter().map(|s| c.symbol(s)).collect();
    let atoms: Vec<_> = gens.iter().chain(&params).cloned().collect();
    let mut state = 977_u64;
    let zero = c.int(0);
    for trial in 0..30 {
        let mut polys = vec![];
        for _ in 0..2 {
            let mut terms = vec![];
            for _ in 0..5 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let mut factors = vec![
                    c.rational(
                        ((state >> 16) % 15) as i64 - 7,
                        ((state >> 8) % 7) as i64 + 1,
                    )
                    .unwrap(),
                ];
                for (i, g) in atoms.iter().enumerate() {
                    factors.push(c.pow_(g, &c.int(((state >> (i * 3 + 20)) % 3) as i64)));
                }
                terms.push(c.mul_(factors));
            }
            polys.push(c.add_(terms));
        }
        let raw = match trial % 3 {
            0 => c.mul_(polys),
            1 => c.pow_(&polys[0], &c.int(2)),
            _ => c.add_(vec![polys[0].clone(), c.neg_(&polys[0]), polys[1].clone()]),
        };
        let Some(direct) = c.heurisch_param_numer(&raw, &gens) else {
            // Only parameter-free numerators are left to the exact path.
            assert!(c.heurisch_exact_numer(&raw, &gens).is_some());
            continue;
        };
        let direct: BTreeMap<_, _> = direct.into_iter().collect();
        let expanded = c.expand(&raw).unwrap();
        let expected: BTreeMap<_, _> = c
            .parallel_dict_if_gens_dense(&[expanded], &gens)
            .unwrap()
            .pop()
            .unwrap()
            .into_iter()
            .filter(|(_, v)| *v != zero)
            .map(|(m, v)| (occurring(&monom_usize(&m)), v))
            .collect();
        assert_eq!(direct, expected);
    }
    let x = c.symbol("x");
    let y = c.symbol("y");
    assert!(
        c.heurisch_param_numer(
            &c.mul_(vec![c.float(0.5), y.clone()]),
            std::slice::from_ref(&x)
        )
        .is_none()
    );
    assert!(
        c.heurisch_param_numer(&c.mf(crate::Func::Sin, &x), std::slice::from_ref(&x))
            .is_none()
    );
    assert!(
        c.heurisch_param_numer(&x, std::slice::from_ref(&x))
            .is_none()
    );
}

#[test]
fn constant_and_function_parameters_match_full_expansion() {
    use std::collections::BTreeMap;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let a = c.symbol("a");
    let q = c.symbol("q");
    let pi = c.intern(Node::Special(Special::Pi));
    let e1 = c.mf(crate::Func::Exp, &c.pow_(&c.int(100), &c.neg_(&q)));
    let e2 = c.mf(
        crate::Func::Exp,
        &c.mul_(vec![c.int(2), c.pow_(&c.int(100), &c.neg_(&q))]),
    );
    let s1 = c.add_(vec![
        c.pow_(&x, &c.int(2)),
        c.mul_(vec![c.int(-2), x.clone(), pi.clone()]),
        e2.clone(),
        c.pow_(&pi, &c.int(2)),
    ]);
    let s2 = c.add_(vec![
        c.mul_(vec![a.clone(), e1.clone()]),
        x.clone(),
        c.mul_(vec![e1.clone(), pi.clone()]),
    ]);
    let raw = c.add_(vec![
        c.mul_(vec![c.pow_(&s1, &c.int(3)), s2.clone()]),
        c.mul_(vec![c.int(-1), c.pow_(&s2, &c.int(2)), e1.clone()]),
    ]);
    let gens = [x, a];
    let direct: BTreeMap<_, _> = c
        .heurisch_param_numer(&raw, &gens)
        .expect("parametric conversion")
        .into_iter()
        .collect();
    let expanded = c.expand(&raw).unwrap();
    let expected: BTreeMap<_, _> = c
        .parallel_dict_if_gens_dense(&[expanded], &gens)
        .unwrap()
        .pop()
        .unwrap()
        .into_iter()
        .filter(|(_, v)| !v.is_zero())
        .map(|(m, v)| (occurring(&monom_usize(&m)), v))
        .collect();
    assert_eq!(direct, expected);
}

#[test]
fn direct_linear_system_preserves_nonlinear_rejection_and_float_fallback() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    assert_eq!(
        c.heurisch_linsys(&c.int(0), &[], &[]).unwrap(),
        Some(vec![])
    );
    assert_eq!(c.heurisch_linsys(&c.int(1), &[], &[]).unwrap(), None);
    let x = c.symbol("x");
    let a = c.symbol("a");
    let nonlinear = c.add_(vec![x.clone(), c.pow_(&a, &c.int(2))]);
    assert!(
        matches!(c.heurisch_linsys(&nonlinear,std::slice::from_ref(&x),std::slice::from_ref(&a)),
            Err(Error::Polynomial(message)) if message.contains("Nonlinear term"))
    );
    let raw = c.mul_(vec![
        x.clone(),
        c.add_(vec![c.mul_(vec![c.float(0.5), a.clone()]), c.int(-1)]),
    ]);
    assert_eq!(
        c.heurisch_linsys(&raw, &[x], std::slice::from_ref(&a))
            .unwrap(),
        Some(vec![(a, c.float(2.0))])
    );
}

#[test]
fn recursive_sparse_conversion_reports_depth_exhaustion_without_native_stack_overflow() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let ring = c.domain_of(&DomainSpec::Poly(Ground::QQ, vec![x.clone()]));
    let mut raw = x;
    for _ in 0..crate::recursion::MAX_DEPTH + 20 {
        raw = c.intern(Node::Pow([raw, c.int(2)]));
    }
    let error = c.sympy_to_coef(&raw, &ring).unwrap_err();
    assert!(crate::recursion::is_recursion_error(&error));
}

#[test]
fn rational_rref_matches_original_gauss_jordan() {
    let dom = Dom::QQ;
    let mut state = 593_u64;
    for m in 0..9 {
        for n in 1..12 {
            for density in [1, 3, 7] {
                let mut matrix = vec![vec![dom.zero(); n]; m];
                for row in &mut matrix {
                    for value in row {
                        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                        if (state >> 32) % 8 < density {
                            *value = dom
                                .quo(
                                    &dom.from_int(((state >> 16) % 11) as i64 - 5),
                                    &dom.from_int(((state >> 8) % 7) as i64 + 1),
                                )
                                .unwrap();
                        }
                    }
                }
                let mut expected = matrix.clone();
                let pivots = ddm_irref_gj(&mut expected, &dom).unwrap();
                assert_eq!(ddm_irref(&mut matrix, &dom).unwrap(), pivots);
                assert_eq!(matrix, expected);
            }
        }
    }
}

/// The packed parametric conversion gives the terms of full expansion and
/// term collection, with parameters, named constants, `I` and square roots
/// (whose squares must reduce, and whose products combine) in the
/// coefficients and a repeated unknown at its
/// last position; a product of two unknowns is left to the general path.
#[test]
fn linear_parametric_conversion_matches_full_expansion() {
    use std::collections::BTreeMap;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let vs: Vec<_> = ["x", "y"].into_iter().map(|s| c.symbol(s)).collect();
    let ks: Vec<_> = ["A0", "A1", "A0", "A2"]
        .into_iter()
        .map(|s| c.symbol(s))
        .collect();
    let distinct = [
        vs[0].clone(),
        vs[1].clone(),
        ks[0].clone(),
        ks[1].clone(),
        ks[3].clone(),
    ];
    let pi = c.intern(Node::Special(Special::Pi));
    let i = c.intern(Node::Special(Special::ImaginaryUnit));
    let sqrt = |n: i64| c.pow_(&c.int(n), &c.rational(1, 2).unwrap());
    let params = [
        c.symbol("a"),
        c.symbol("b"),
        pi,
        i,
        sqrt(2),
        sqrt(3),
        sqrt(6),
    ];
    let mut state = 4111_u64;
    let mut next = |m: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % m
    };
    let zero = c.int(0);
    for trial in 0..60 {
        let scalar = |next: &mut dyn FnMut(u64) -> u64| {
            let terms: Vec<_> = (0..3)
                .map(|_| {
                    let mut f = vec![c.rational(next(9) as i64 - 4, next(3) as i64 + 1).unwrap()];
                    for v in &vs {
                        f.push(c.pow_(v, &c.int(next(3) as i64)));
                    }
                    for p in &params {
                        f.push(c.pow_(p, &c.int(next(3) as i64)));
                    }
                    c.mul_(f)
                })
                .collect();
            c.add_(terms)
        };
        let lin: Vec<_> = ks
            .iter()
            .map(|k| c.mul_(vec![k.clone(), scalar(&mut next)]))
            .collect();
        let q = scalar(&mut next);
        let raw = c.add_(vec![
            c.mul_(vec![c.add_(lin), c.pow_(&q, &c.int(1 + (trial % 2)))]),
            scalar(&mut next),
        ]);
        let Some(fast) = c.heurisch_linear_param_terms(&raw, &vs, &ks, &distinct) else {
            // Without a parameter the rational paths take it.
            assert!(c.heurisch_linear_numer(&raw, &vs, &ks).is_some(), "{raw}");
            continue;
        };
        let fast: BTreeMap<_, _> = fast.into_iter().collect();
        let expanded = c.expand(&raw).unwrap();
        let expected: BTreeMap<_, _> = c
            .parallel_dict_if_gens_dense(&[expanded], &distinct)
            .unwrap()
            .pop()
            .unwrap()
            .into_iter()
            .filter(|(_, v)| *v != zero)
            .map(|(m, v)| (occurring(&monom_usize(&m)), v))
            .collect();
        assert_eq!(fast, expected, "{raw}");
    }
    let a = &ks[0];
    let nonlinear = c.mul_(vec![
        c.add_(vec![a.clone(), params[0].clone()]),
        c.add_(vec![ks[1].clone(), vs[0].clone()]),
    ]);
    assert!(
        c.heurisch_linear_param_terms(&nonlinear, &vs, &ks, &distinct)
            .is_none()
    );
    let float = c.mul_(vec![c.float(0.5), params[0].clone(), a.clone()]);
    assert!(
        c.heurisch_linear_param_terms(&float, &vs, &ks, &distinct)
            .is_none()
    );
}

/// The sparse rational solve (connected components, sparse Gauss-Jordan)
/// gives the pivots and right-hand sides of dense Gauss-Jordan over the
/// whole system, and reports an inconsistent system.
#[test]
fn rational_component_solve_matches_dense_gauss_jordan() {
    use std::collections::BTreeMap;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let dom = Dom::QQ;
    let mut state = 8161_u64;
    let mut next = |m: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % m
    };
    let mut inconsistent = 0;
    for _ in 0..200 {
        let (m, n) = (1 + next(14) as usize, 1 + next(10) as usize);
        let coeffs: Vec<Expr> = (0..n).map(|j| c.symbol(&format!("A{j}"))).collect();
        let mut dense = vec![vec![dom.zero(); n + 1]; m];
        let mut eqs = vec![];
        let keys: Vec<Vec<usize>> = (0..m).map(|r| vec![r]).collect();
        for row in dense.iter_mut() {
            let mut e = Eq {
                coeffs: vec![],
                rhs: dom.zero(),
            };
            for (j, v) in row.iter_mut().enumerate().take(n) {
                if next(4) == 0 {
                    *v = dom
                        .quo(
                            &dom.from_int(next(41) as i64 - 20),
                            &dom.from_int(next(9) as i64 + 1),
                        )
                        .unwrap();
                    if !v.is_zero() {
                        e.coeffs.push((j, v.clone()));
                    }
                }
            }
            if next(3) == 0 {
                e.rhs = dom.from_int(next(11) as i64 - 5);
                row[n] = dom.neg(&e.rhs);
            }
            eqs.push(e);
        }
        let mut expected = dense.clone();
        let pivots = ddm_irref_gj(&mut expected, &dom).unwrap();
        let got = c.heurisch_solve_eqs(&keys, eqs, &dom, &coeffs).unwrap();
        if pivots.last() == Some(&n) {
            inconsistent += 1;
            assert_eq!(got, None);
            continue;
        }
        let want: BTreeMap<String, Expr> = pivots
            .iter()
            .enumerate()
            .map(|(i, &p)| (coeffs[p].to_string(), coef_to_expr(&c, &expected[i][n])))
            .collect();
        let got: BTreeMap<String, Expr> = got
            .expect("consistent")
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        assert_eq!(got, want);
    }
    assert!(inconsistent > 0);
}

/// Over `EX` with algebraic coefficients, the solve through the exact field
/// (structure over `QQ<alpha>(a)`, then the nonzero pivots over `EX`) gives
/// the nonzero values of dense Gauss-Jordan over the whole system, equal as
/// numbers whatever their form, and reports an inconsistent system.
#[test]
fn algebraic_component_solve_matches_dense_gauss_jordan() {
    use std::collections::BTreeMap;
    let c = Context::new();
    crate::test_support::install_subsystems();
    let dom = c.ex_domain();
    let half = c.rational(1, 2).unwrap();
    let sqrt = |n: i64| c.pow_(&c.int(n), &half);
    let a = c.symbol("a");
    let i = c.intern(Node::Special(Special::ImaginaryUnit));
    let pool = [
        c.int(1),
        c.int(-2),
        c.rational(3, 4).unwrap(),
        sqrt(2),
        c.add_(vec![c.int(1), sqrt(3)]),
        c.mul_(vec![a.clone(), sqrt(2)]),
        c.add_(vec![a.clone(), c.int(-1)]),
        c.mul_(vec![i.clone(), sqrt(6)]),
        c.div_(&sqrt(2), &c.add_(vec![a.clone(), c.int(2)])),
    ];
    let mut state = 2741_u64;
    let mut next = |m: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % m
    };
    let (mut inconsistent, mut solved) = (0, 0);
    for _ in 0..120 {
        let (m, n) = (1 + next(6) as usize, 1 + next(5) as usize);
        let coeffs: Vec<Expr> = (0..n).map(|j| c.symbol(&format!("A{j}"))).collect();
        let mut dense = vec![vec![dom.zero(); n + 1]; m];
        let keys: Vec<Vec<usize>> = (0..m).map(|r| vec![r]).collect();
        for row in dense.iter_mut() {
            for v in row.iter_mut().take(n) {
                if next(3) == 0 {
                    *v = expr_to_coef(&pool[next(pool.len() as u64) as usize], &dom).unwrap();
                }
            }
            if next(2) == 0 {
                row[n] = expr_to_coef(&pool[next(pool.len() as u64) as usize], &dom).unwrap();
            }
        }
        // A sqrt(2) in the system keeps the field path in use.
        dense[0][0] = expr_to_coef(&sqrt(2), &dom).unwrap();
        // The terms as `heurisch_linsys` collects them: `(row, unknown,
        // coefficient)`, the constant term the negated right-hand side.
        let mut terms = vec![];
        for (r, row) in dense.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                if !v.is_zero() {
                    let e = coef_to_expr(&c, v);
                    terms.push(match j < n {
                        true => (r, Some(j), e),
                        false => (r, None, c.neg_(&e)),
                    });
                }
            }
        }
        let mut expected = dense.clone();
        let pivots = ddm_irref_gj(&mut expected, &dom).unwrap();
        let got = c
            .heurisch_solve_by_field(&keys, &terms, &coeffs)
            .unwrap()
            .expect("an algebraic function field");
        if pivots.last() == Some(&n) {
            inconsistent += 1;
            assert_eq!(got, None);
            continue;
        }
        let values: Vec<Expr> = pivots
            .iter()
            .enumerate()
            .map(|(r, _)| coef_to_expr(&c, &expected[r][n]))
            .collect();
        let got = got.expect("consistent");
        let all: Vec<Expr> = values
            .iter()
            .chain(got.iter().map(|(_, v)| v))
            .cloned()
            .chain([sqrt(2)])
            .collect();
        let field = field::Field::of(&c, &all).expect("an algebraic function field");
        let value = |e: &Expr| field.element(e).expect("in the field");
        let want: BTreeMap<String, Coef> = pivots
            .iter()
            .zip(&values)
            .map(|(&p, v)| (coeffs[p].to_string(), value(v)))
            .filter(|(_, v)| !v.is_zero())
            .collect();
        let got: BTreeMap<String, Coef> = got
            .into_iter()
            .map(|(k, v)| (k.to_string(), value(&v)))
            .filter(|(_, v)| !v.is_zero())
            .collect();
        assert_eq!(
            got.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>()
        );
        for (k, v) in &got {
            assert!(field.dom.try_sub(v, &want[k]).unwrap().is_zero(), "{k}");
        }
        solved += 1;
    }
    assert!(inconsistent > 0 && solved > 0);
}
