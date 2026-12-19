//! Kernel unit tests of `bela_matrix` that reach subsystems through
//! kernel hooks (simplify, the solvers, summation): they run here, with
//! every subsystem installed, since a kernel unit test cannot depend on
//! the subsystem crates.
#![allow(unused_imports)]
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::PyopsContext as _;
use bela_matrix::prelude::ReduceContext as _;
use bela_matrix::prelude::SolveContext as _;
use bela_matrix::prelude::VectorsContext as _;

fn install() {
    bela_engine::install_all();
}

/// From `crates/bela-core/src/matrix/dm/symbolic/tests.rs`.
mod matrix_dm_symbolic_tests {
    use super::install;
    use std::time::Instant;
    use bela_core::assume::Fact;
    use bela_core::matrix_data::DetMethod;
    use bela_core::matrix_data::Matrix;
    use bela_core::matrix_data::ZeroTest;
    use bela_core::*;
    use bela_matrix::NativeElimination;
    use bela_matrix::dm::symbolic::*;
    #[allow(unused_imports)]
    use bela_matrix::prelude::*;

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

    #[test]
    fn symbolic_domain_rank_matches_expression_path() {
        install();
        let c = Context::new();
        let m = linear(&c, 3, 4);
        let mut deficient = m.clone();
        for j in 0..4 {
            deficient.data[2 * 4 + j] = deficient.get(0, j).clone();
        }
        for m in [m, deficient] {
            let expected = c
                .matrix_rank_with(
                    &m,
                    &mut NativeElimination {
                        context: &c,
                        zero: ZeroTest::IsZero,
                    },
                )
                .unwrap();
            assert_eq!(c.matrix_rank_polynomial(&m).unwrap(), Some(expected));
        }
        assert!(
            c.matrix_rank_polynomial(&Matrix::new(3, 3, vec![c.one(); 9]))
                .unwrap()
                .is_none()
        );
        assert!(
            c.matrix_rank_polynomial(&linear(&c, 2, 3))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn symbolic_domain_rref_and_nullspace_preserve_expression_forms() {
        install();
        let c = Context::new();
        let m = linear(&c, 3, 4);
        let (old, old_pivots) = c
            .matrix_rref_with(
                &m,
                true,
                &mut NativeElimination {
                    context: &c,
                    zero: ZeroTest::IsZero,
                },
            )
            .unwrap();
        let (new, new_pivots) = c.matrix_rref_polynomial(&m).unwrap().unwrap();
        assert_eq!(old.data, new.data);
        assert_eq!(old_pivots, new_pivots);
        let old = c
            .matrix_basis_with(
                &m,
                "nullspace",
                &mut NativeElimination {
                    context: &c,
                    zero: ZeroTest::IsZero,
                },
            )
            .unwrap();
        let new = c.matrix_nullspace_polynomial(&m).unwrap().unwrap();
        assert_eq!(old.len(), new.len());
        for (a, b) in old.iter().zip(&new) {
            assert_eq!(a.data, b.data);
        }
        let previous = bela_matrix::dotprodsimp_state();
        struct Restore(Option<bool>);
        impl Drop for Restore {
            fn drop(&mut self) {
                bela_matrix::set_dotprodsimp_state(self.0);
            }
        }
        let _restore = Restore(previous);
        bela_matrix::set_dotprodsimp_state(Some(false));
        assert!(c.matrix_rref_polynomial(&m).unwrap().is_none());
        assert!(c.matrix_nullspace_polynomial(&m).unwrap().is_none());
    }
}

/// From `crates/bela-core/src/matrix/predicates.rs`.
mod matrix_predicates {
    use super::install;
    use bela_core::matrix_data::Matrix;
    use bela_core::*;
    use bela_matrix::predicates::*;

    #[test]
    fn symmetry_simplification_handles_trigonometric_identities() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let sin = c.func_(Func::Sin, vec![x.clone()]);
        let cos = c.func_(Func::Cos, vec![x]);
        let trig = c.op_add(&c.pow_(&sin, &c.int(2)), &c.pow_(&cos, &c.int(2)));
        let m = Matrix::new(2, 2, vec![c.zero(), trig.clone(), c.one(), c.zero()]);
        assert_eq!(
            c.matrix_structure(&m, Structure::Symmetric { simplify: true }),
            Some(true)
        );
        assert_eq!(
            c.matrix_structure(&m, Structure::Symmetric { simplify: false }),
            Some(false)
        );
        let m = Matrix::new(2, 2, vec![c.zero(), trig, c.int(-1), c.zero()]);
        assert_eq!(
            c.matrix_structure(&m, Structure::AntiSymmetric { simplify: true }),
            Some(true)
        );
    }
}

/// From `crates/bela-core/src/matrix/tests.rs`.
mod matrix_tests {
    use super::install;
    use bela_core::*;
    #[allow(unused_imports)]
    use bela_matrix::prelude::*;
    use bela_matrix::*;

    #[test]
    fn charpoly_structural_factor_comparison_and_recovery() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let matrix = Matrix::new(
            2,
            2,
            vec![
                x.clone(),
                c.func_(bela_core::Func::Tan, vec![x.clone()]),
                c.zero(),
                c.zero(),
            ],
        );
        // #28805: structural factor ordering must not ask whether x < 0.
        let (coefficients, _) = c.matrix_charpoly(&matrix).unwrap();
        assert_eq!(coefficients, vec![c.one(), c.neg_(&x), c.zero()]);
        assert!(bela_core::build::take_pending_error().is_none());

        let p = c
            .symbol_with("p", &[(bela_core::assume::Fact::Positive, true)])
            .unwrap();
        let matrix = Matrix::new(
            2,
            2,
            vec![
                p.clone(),
                c.func_(bela_core::Func::Tan, vec![p.clone()]),
                c.zero(),
                c.zero(),
            ],
        );
        let (coefficients, _) = c.matrix_charpoly(&matrix).unwrap();
        assert_eq!(coefficients, vec![c.one(), c.neg_(&p), c.zero()]);
        assert!(bela_core::build::take_pending_error().is_none());
    }

    #[test]
    fn exact_elimination_simplified_entries_and_row_swaps() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let s = c.op_sub(
            &c.pow_(&c.op_add(&x, &c.one()), &c.int(2)),
            &c.op_add(
                &c.pow_(&x, &c.int(2)),
                &c.op_add(&c.op_mul(&c.int(2), &x), &c.one()),
            ),
        );
        let mut policy = NativeElimination {
            context: &c,
            zero: ZeroTest::IsZero,
        };
        let p = c
            .find_pivot_with(&[s.clone(), x.clone()], &mut policy)
            .unwrap();
        assert_eq!(p.offset, Some(1));
        assert!(p.assumed);
        assert_eq!(p.newly_determined, vec![(0, c.zero())]);
        let a = Matrix::new(2, 2, vec![s, c.one(), x.clone(), c.int(2)]);
        let r = c
            .matrix_row_reduce_with(&a, true, false, false, &mut policy)
            .unwrap();
        assert_eq!(r.swaps, vec![(0, 1)]);
        assert_eq!(r.pivots, vec![0, 1]);
        assert_eq!(
            r.matrix,
            Matrix::new(2, 2, vec![x, c.int(2), c.zero(), c.one()])
        );
    }

    #[test]
    fn master_vector_pseudoinverse_and_dependent_qr() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let row = Matrix::new(1, 2, vec![x.clone(), y.clone()]);
        let p = c.matrix_pinv_vector(&row).unwrap().unwrap();
        let norm = c.matrix_dot(&row, &row, Conjugate::Left).unwrap();
        assert_eq!(
            p,
            c.mat_over(&c.matrix_conjugate(&row.transpose()), &norm)
                .unwrap()
        );
        assert!(c.matrix_pinv_vector(&Matrix::eye(&c, 2)).unwrap().is_none());
        let nc = c
            .symbol_with("N", &[(bela_core::assume::Fact::Commutative, false)])
            .unwrap();
        for vector in [
            Matrix::new(1, 2, vec![nc.clone(), c.one()]),
            Matrix::new(2, 1, vec![nc, c.one()]),
        ] {
            assert!(c.matrix_pinv_vector(&vector).unwrap().is_none());
        }
        let a = c
            .symbol_with("a", &[(bela_core::assume::Fact::Real, true)])
            .unwrap();
        let b = c
            .symbol_with("b", &[(bela_core::assume::Fact::Real, true)])
            .unwrap();
        let k = c
            .symbol_with("k", &[(bela_core::assume::Fact::Real, true)])
            .unwrap();
        let matrix = Matrix::new(
            2,
            2,
            vec![a.clone(), c.op_mul(&k, &a), b.clone(), c.op_mul(&k, &b)],
        );
        let (q, r) = c.matrix_qr(&matrix, false).unwrap();
        assert_eq!((q.cols, r.rows), (1, 1));
        assert_eq!(c.matrix_rank(&matrix).unwrap(), 1);
        let residual = c.matrix_sub(&c.matrix_mul(&q, &r), &matrix);
        assert!(
            residual
                .data
                .iter()
                .all(|e| c.equals(e, &c.zero()).unwrap() == Some(true))
        );
    }

    #[test]
    fn qr_bounds_division_obeys_priority_and_work_container_metadata() {
        install();
        let c = Context::new();
        let bounds = c.accum_new(&c.one(), &c.int(2)).unwrap();
        let m = Matrix::new(1, 1, vec![bounds.clone()]);
        assert!(c.matrix_qr(&m, false).is_ok());
        assert!(
            matches!(c.matrix_qr(&m, true), Err(MatrixError::Type(message))
            if message == "unsupported operand type(s) for /=: 'MutableDenseMatrix' and 'AccumulationBounds'")
        );
        assert!(matches!(c.matrix_qr_named(&m, true, "MutableSparseMatrix"),
            Err(MatrixError::Type(message))
            if message == "unsupported operand type(s) for /=: 'MutableSparseMatrix' and 'AccumulationBounds'"));
        assert!(
            matches!(c.mat_over(&m, &bounds), Err(MatrixError::Type(message))
            if message == "unsupported operand type(s) for /: 'MutableDenseMatrix' and 'AccumulationBounds'")
        );
    }
}

/// Domain elimination over QQ[x, y] and ZZ_I[x, y] against expression
/// elimination (which needs the simplification subsystem).
mod matrix_dm_symbolic_properties {
    use super::install;
    use bela_core::matrix_data::Matrix;
    use bela_core::matrix_data::ZeroTest;
    use bela_core::*;
    use bela_matrix::NativeElimination;
    #[allow(unused_imports)]
    use bela_matrix::prelude::*;

    /// A matrix over ZZ_I[x, y] with entries `(a + b*I)*x + c*y + d*I`, or
    /// over QQ[x, y] with entries `a*x + c*y + d/2`; the last row optionally
    /// the sum of the first two times `1 + I` or 3 (rank deficient).
    fn sample(
        c: &Context,
        gaussian: bool,
        cols: usize,
        codes: &[(i8, i8, i8, i8)],
        deficient: bool,
    ) -> Matrix {
        let rows = 3;
        let (x, y, i) = (
            c.symbol("x"),
            c.symbol("y"),
            c.special(Special::ImaginaryUnit),
        );
        let int = |v: i8| c.int(i64::from(v));
        let mut data: Vec<Expr> = codes[..rows * cols]
            .iter()
            .map(|&(a, b, k, d)| {
                let (x_coefficient, constant) = if gaussian {
                    (
                        c.add_(vec![int(a), c.mul_(vec![int(b), i.clone()])]),
                        c.mul_(vec![int(d), i.clone()]),
                    )
                } else {
                    (int(a), c.div_(&int(d), &c.int(2)))
                };
                c.add_(vec![
                    c.mul_(vec![x_coefficient, x.clone()]),
                    c.mul_(vec![int(k), y.clone()]),
                    constant,
                ])
            })
            .collect();
        if deficient {
            let scale = if gaussian {
                c.add_(vec![c.one(), i.clone()])
            } else {
                c.int(3)
            };
            for j in 0..cols {
                let sum = c.add_(vec![data[j].clone(), data[cols + j].clone()]);
                data[(rows - 1) * cols + j] = c.mul_(vec![scale.clone(), sum]);
            }
        }
        Matrix::new(rows, cols, data)
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig { cases: 8, ..Default::default() })]

        /// Over QQ[x, y] and ZZ_I[x, y] the domain rank, column space, rref
        /// and null space agree with expression elimination (over ZZ_I rref
        /// and null space whenever the domain path answers, which it must for
        /// full column rank), and the null space vectors are annihilated.
        #[test]
        fn domain_elimination_matches_expressions(
            gaussian in proptest::prelude::any::<bool>(),
            codes in proptest::collection::vec((-2i8..=2, -2i8..=2, -2i8..=2, -2i8..=2), 12),
            cols in 3usize..=4,
            deficient in proptest::prelude::any::<bool>(),
        ) {
            install();
            let c = Context::new();
            let m = sample(&c, gaussian, cols, &codes, deficient);
            let mut policy = NativeElimination { context: &c, zero: ZeroTest::IsZero };
            let rank = c.matrix_rank_with(&m, &mut policy).unwrap();
            proptest::prop_assert_eq!(c.matrix_rank_polynomial(&m).unwrap(), Some(rank));
            let columns = c.matrix_basis_with(&m, "columnspace", &mut policy).unwrap();
            let fast = c.matrix_columnspace_polynomial(&m).unwrap().unwrap();
            proptest::prop_assert_eq!(
                fast.iter().map(|v| &v.data).collect::<Vec<_>>(),
                columns.iter().map(|v| &v.data).collect::<Vec<_>>()
            );
            let (reduced, pivots) = c.matrix_rref_with(&m, true, &mut policy).unwrap();
            match c.matrix_rref_polynomial(&m).unwrap() {
                Some((fast, fast_pivots)) => {
                    // Equal as rational functions. The printed forms can differ
                    // (2*y/(2*x - y) against -y/(-x + y/2)); T0762 tracks which
                    // form each path should return.
                    proptest::prop_assert_eq!(fast.data.len(), reduced.data.len());
                    for (a, b) in fast.data.iter().zip(&reduced.data) {
                        let difference = c.add_(vec![a.clone(), c.mul_(vec![c.int(-1), b.clone()])]);
                        proptest::prop_assert!(
                            c.cancel(&difference, &[]).unwrap().is_zero(),
                            "rref entries differ: {} vs {}", a, b
                        );
                    }
                    proptest::prop_assert_eq!(fast_pivots, pivots);
                }
                None => proptest::prop_assert!(gaussian && pivots.len() < cols),
            }
            if let Some(basis) = c.matrix_nullspace_polynomial(&m).unwrap() {
                let slow = c.matrix_basis_with(&m, "nullspace", &mut policy).unwrap();
                proptest::prop_assert_eq!(basis.len(), slow.len());
                for v in &basis {
                    for e in c.matrix_mul(&m, v).data {
                        proptest::prop_assert!(c.cancel(&e, &[]).unwrap().is_zero());
                    }
                }
            }
        }
    }
}
