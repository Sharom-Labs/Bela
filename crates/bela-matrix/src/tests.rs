use super::*;
use crate::error::Error;
#[allow(unused_imports)]
use crate::prelude::*;

fn m(c: &Context, rows: usize, cols: usize, v: &[i64]) -> Matrix {
    Matrix::new(rows, cols, v.iter().map(|&x| c.int(x)).collect())
}

#[test]
fn products_and_determinants() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = m(&c, 2, 2, &[1, 2, 3, 4]);
    let p = c.matrix_mul(&a, &a);
    assert_eq!(p, m(&c, 2, 2, &[7, 10, 15, 22]));
    let b = m(&c, 4, 4, &[2, 1, 0, 3, 1, 5, 2, 0, 0, 2, 7, 1, 4, 0, 1, 3]);
    for method in [
        DetMethod::Bareiss,
        DetMethod::Berkowitz,
        DetMethod::LU,
        DetMethod::Bird,
        DetMethod::Laplace,
    ] {
        assert_eq!(c.matrix_det(&b, method).unwrap(), c.int(-230), "{method:?}");
    }
}

#[test]
fn inverse_and_rref() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = m(&c, 2, 2, &[1, 2, 3, 4]);
    let inv = c.matrix_inv(&a).unwrap();
    assert_eq!(c.matrix_mul(&a, &inv), Matrix::eye(&c, 2));
    let s = m(&c, 2, 2, &[1, 2, 2, 4]);
    assert!(matches!(
        c.matrix_inv(&s),
        Err(MatrixError::NonInvertible(_))
    ));
    let (r, piv) = c
        .matrix_rref(&m(&c, 2, 3, &[1, 2, 3, 2, 4, 7]), true)
        .unwrap();
    assert_eq!(piv, vec![0, 2]);
    assert_eq!(r, m(&c, 2, 3, &[1, 2, 0, 0, 0, 1]));
}

#[test]
fn charpoly_coefficients() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (cp, dom) = c.matrix_charpoly(&m(&c, 2, 2, &[1, 2, 3, 4])).unwrap();
    assert_eq!(dom.0, "ZZ");
    assert_eq!(cp, vec![c.int(1), c.int(-5), c.int(-2)]);
}

#[test]
fn charpoly_off_block_powers_preserve_the_original_domain() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let exponent = c.integer(crate::Integer::from_big(
        num_bigint::BigInt::from(u64::MAX) + 2u8,
    ));
    for base in [&x, &y] {
        let power = c.pow_(base, &exponent);
        let matrix = Matrix::new(
            3,
            3,
            vec![
                c.zero(),
                c.zero(),
                power,
                c.zero(),
                c.zero(),
                c.one(),
                c.zero(),
                x.clone(),
                c.zero(),
            ],
        );
        let (coefficients, (ground, kind, gens)) = c.matrix_charpoly(&matrix).unwrap();
        assert_eq!(coefficients, vec![c.one(), c.zero(), c.neg_(&x), c.zero()]);
        assert_eq!(ground, "ZZ");
        assert_eq!(kind, "[]");
        assert_eq!(
            gens,
            if base == &x {
                vec![x.clone()]
            } else {
                vec![x.clone(), y.clone()]
            }
        );
        assert!(crate::build::take_pending_error().is_none());
    }
}

#[test]
fn charpoly_coupled_arbitrary_coefficient_exponents() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let exponent = c.integer(crate::Integer::from_big(
        (num_bigint::BigInt::from(1u8) << 128usize) + 1u8,
    ));
    let power = c.pow_(&x, &exponent);
    let matrix = Matrix::new(
        3,
        3,
        vec![
            c.zero(),
            c.one(),
            power.clone(),
            c.one(),
            c.zero(),
            c.one(),
            c.one(),
            x.clone(),
            c.zero(),
        ],
    );
    let (coefficients, (ground, kind, generators)) = c.matrix_charpoly(&matrix).unwrap();
    assert_eq!(ground, "ZZ");
    assert_eq!(kind, "[]");
    assert_eq!(generators, vec![x.clone()]);
    assert_eq!(
        coefficients,
        vec![
            c.one(),
            c.zero(),
            c.neg_(&c.add_(vec![c.one(), x.clone(), power.clone()])),
            c.neg_(&c.add_(vec![c.one(), c.mul_(vec![x, power])])),
        ]
    );
    assert!(crate::build::take_pending_error().is_none());
}

#[test]
fn exact_elimination_fraction_free_factors() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = m(&c, 3, 3, &[0, 2, 1, 3, 1, 4, 2, 3, 1]);
    let (p, l, d, u) = c.matrix_lu_ff(&a).unwrap();
    assert_eq!(p, m(&c, 3, 3, &[0, 1, 0, 1, 0, 0, 0, 0, 1]));
    assert_eq!(l, m(&c, 3, 3, &[3, 0, 0, 0, 6, 0, 2, 7, 1]));
    assert_eq!(d, m(&c, 3, 3, &[3, 0, 0, 0, 18, 0, 0, 0, 6]));
    assert_eq!(u, m(&c, 3, 3, &[3, 1, 4, 0, 6, 3, 0, 0, -17]));
    let reconstructed = c.matrix_mul(&c.matrix_mul(&l, &c.matrix_inv(&d).unwrap()), &u);
    assert_eq!(c.matrix_mul(&p, &a), reconstructed);
    assert!(matches!(
        c.matrix_lu_ff(&Matrix::zeros(&c, 0, 0)),
        Err(MatrixError::Index(_))
    ));
    assert!(matches!(
        c.matrix_lu_ff(&Matrix::zeros(&c, 3, 3)),
        Err(MatrixError::Value(_))
    ));
}

#[test]
fn exact_elimination_shared_native_workflow() {
    crate::test_support::install_subsystems();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let a = m(&c, 2, 3, &[1, 2, 3, 2, 4, 6]);
    let b = m(&c, 2, 2, &[1, 2, 2, 4]);
    let before = a.clone();
    let mut p = NativeElimination {
        context: &c,
        zero: ZeroTest::IsZero,
    };
    let (red, pivots) = c.matrix_rref_with(&a, true, &mut p).unwrap();
    assert_eq!(red, m(&c, 2, 3, &[1, 2, 3, 0, 0, 0]));
    assert_eq!(pivots, vec![0]);
    assert_eq!(c.matrix_rank_with(&a, &mut p).unwrap(), pivots.len());
    let null = c.matrix_basis_with(&a, "nullspace", &mut p).unwrap();
    assert_eq!(
        null,
        vec![m(&c, 3, 1, &[-2, 1, 0]), m(&c, 3, 1, &[-3, 0, 1])]
    );
    let solved = c.matrix_gauss_jordan_solve(&a, &b).unwrap();
    for e in c.matrix_sub(&c.matrix_mul(&a, &solved.solution), &b).data {
        assert_eq!(c.cancel(&e, &[]).unwrap(), c.zero());
    }
    assert_eq!(a, before);
    assert!(
        c.matrix_gauss_jordan_solve(&a, &m(&c, 2, 1, &[1, 3]))
            .is_err()
    );
}

#[test]
fn exact_elimination_policy_failure_and_fast_path() {
    crate::test_support::install_subsystems();
    struct Fails;
    impl EliminationPolicy for Fails {
        type Value = Option<bool>;
        type Error = MatrixError;
        fn test(&mut self, _: &Expr) -> MResult<Self::Value> {
            Err(MatrixError::Value("sentinel".into()))
        }
        fn truth(&self, v: &Self::Value) -> MResult<bool> {
            Ok(*v == Some(true))
        }
        fn eq(&self, v: &Self::Value, b: bool) -> MResult<bool> {
            Ok(*v == Some(b))
        }
        fn unknown(&self, v: &Self::Value) -> bool {
            v.is_none()
        }
        fn false_identity(&self, v: &Self::Value) -> bool {
            *v == Some(false)
        }
        fn simplify(&mut self, x: &Expr) -> MResult<Expr> {
            Ok(x.clone())
        }
    }
    let c = Context::new();
    let a = Matrix::eye(&c, 3);
    assert!(c.matrix_rref_with(&a, true, &mut Fails).is_ok());
    assert!(
        c.matrix_row_reduce_with(&a, true, false, false, &mut Fails)
            .is_err()
    );
    assert!(c.matrix_inverse_with(&a, "GE", &mut Fails).is_err());
    assert!(c.matrix_inverse_with(&a, "LU", &mut Fails).is_ok());
    assert!(c.matrix_det_with(&a, DetMethod::LU, &mut Fails).is_ok());
    let full = m(&c, 4, 4, &[0, 2, 1, 3, 3, 1, 4, 2, 2, 3, 1, 1, 1, 1, 2, 4]);
    assert!(
        c.matrix_det_with(&full, DetMethod::Bareiss, &mut Fails)
            .is_err()
    );
}

#[test]
fn numeric_pivot_ties_keep_first_precision() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let low = c.float(1.0);
    let crate::number::Number::Float(f) = low.as_number().unwrap() else {
        panic!("a Float was requested");
    };
    let high = c.float_mpf(f.mpf().clone(), 136, false);
    for pair in [
        vec![low.clone(), high.clone()],
        vec![high.clone(), low],
        vec![c.one(), high.clone()],
        vec![high, c.one()],
    ] {
        let pivot = c.find_reasonable_pivot(&pair, ZeroTest::IsZero);
        assert_eq!(pivot.offset, Some(0));
        assert_eq!(pivot.value, Some(pair[0].clone()));
    }
}

#[test]
fn master_empty_diagonal_and_extended_scalar_products() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let empty = Matrix::zeros(&c, 0, 0).diagonal(0).unwrap();
    assert_eq!((empty.rows, empty.cols), (1, 0));
    assert!(Matrix::eye(&c, 3).diagonal(3).is_err());
    let inf = c.special(crate::Special::Infinity);
    let nan = c.special(crate::Special::NaN);
    let a = Matrix::new(1, 2, vec![c.zero(), inf.clone()]);
    for reverse in [false, true] {
        assert_eq!(
            c.matrix_scalar_mul(&a, &c.zero(), reverse).data,
            vec![c.zero(), nan.clone()]
        );
        assert_eq!(
            c.matrix_scalar_mul(&a, &inf, reverse).data,
            vec![nan.clone(), inf.clone()]
        );
    }
    assert_eq!(
        c.matrix_mul_elementwise(&a, &Matrix::zeros(&c, 1, 2)).data,
        vec![c.zero(), nan]
    );
}

#[test]
fn diagonal_integer_limits_raise_sympys_errors_without_panicking() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for (rows, cols) in [(0, 0), (3, 3), (usize::MAX, 0), (0, usize::MAX)] {
        let matrix = Matrix::zeros(&c, rows, cols);
        for offset in [i64::MIN, i64::MIN + 1, i64::MAX] {
            let error = matrix.diagonal(offset).unwrap_err();
            // SymPy reads `self[r, c]` before stopping at the edge: an
            // offset past the edge is the indexing's IndexError.
            let start = offset.unsigned_abs() as u128;
            let (r, c) = if offset > 0 { (0, start) } else { (start, 0) };
            let (rows_, cols_) = (rows as u128, cols as u128);
            let expected = if r == rows_ || c == cols_ {
                MatrixError::Value(format!(
                    "\nThe {offset} diagonal is out of range [{}, {}]",
                    1_i128 - rows as i128,
                    cols as i128 - 1
                ))
            } else {
                let past = if r > rows_ { r } else { c };
                MatrixError::Index(format!("Index out of range: a[{past}]"))
            };
            assert_eq!(error, expected);
        }
    }
}

#[test]
fn nilpotency_preserves_empty_rectangles_inexact_leading_terms_and_contexts() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    assert!(c.matrix_is_nilpotent(&m(&c, 0, 3, &[])).unwrap());
    assert!(c.matrix_is_nilpotent(&m(&c, 3, 0, &[])).unwrap());
    assert!(
        c.matrix_is_nilpotent(&m(&c, 2, 2, &[1, 1, -1, -1]))
            .unwrap()
    );
    assert!(!c.matrix_is_nilpotent(&m(&c, 2, 2, &[0, 1, 1, 0])).unwrap());
    assert!(
        !c.matrix_is_nilpotent(&Matrix::new(1, 1, vec![c.float(0.0)]))
            .unwrap()
    );
    assert_eq!(
        c.matrix_is_nilpotent(&m(&c, 1, 2, &[0, 0])).unwrap_err(),
        MatrixError::NonSquare("Nilpotency is valid only for square matrices".into())
    );
    let foreign = Context::new();
    assert_eq!(
        c.matrix_is_nilpotent(&Matrix::new(1, 1, vec![foreign.one()]))
            .unwrap_err(),
        MatrixError::Core(Error::ContextMismatch)
    );
}
