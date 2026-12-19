use super::*;
use crate::NativeElimination;
use crate::expr::Context;
use crate::matrix_data::DetMethod;
use crate::matrix_data::ZeroTest;
#[allow(unused_imports)]
use crate::prelude::*;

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

#[test]
fn symbolic_domain_rejects_exceptional_symbol_assumptions() {
    crate::test_support::install_subsystems();
    use crate::assume::Fact;
    let c = Context::new();
    for fact in [
        (Fact::Zero, true),
        (Fact::Finite, false),
        (Fact::Commutative, false),
    ] {
        let x = c.symbol_with("special", &[fact]).unwrap();
        let mut m = Matrix::new(3, 3, vec![c.one(); 9]);
        for i in 0..3 {
            m.data[3 * i + i] = c.op_add(&x, &c.one());
        }
        assert!(c.exact_symbolic_dm(&m).is_none());
    }
}

#[test]
#[ignore = "explicit same-binary before/after timing"]
fn symbolic_domain_benchmark() {
    crate::test_support::install_subsystems();
    use std::time::Instant;
    let c = Context::new();
    let m = linear(&c, 4, 4);
    let start = Instant::now();
    let old = old_det(&c, &m);
    let before = start.elapsed();
    let start = Instant::now();
    let new = c.matrix_det_polynomial(&m).unwrap().unwrap();
    let after = start.elapsed();
    assert_eq!(old, new);
    eprintln!("symbolic 4x4 det: expression={before:?} domain={after:?}");
    let m = linear(&c, 3, 4);
    let start = Instant::now();
    let old = c
        .matrix_rank_with(
            &m,
            &mut NativeElimination {
                context: &c,
                zero: ZeroTest::IsZero,
            },
        )
        .unwrap();
    let before = start.elapsed();
    let start = Instant::now();
    let new = c.matrix_rank_polynomial(&m).unwrap().unwrap();
    let after = start.elapsed();
    assert_eq!(old, new);
    eprintln!("symbolic 3x4 rank: expression={before:?} domain={after:?}");
    let start = Instant::now();
    let (old, pivots) = c
        .matrix_rref_with(
            &m,
            true,
            &mut NativeElimination {
                context: &c,
                zero: ZeroTest::IsZero,
            },
        )
        .unwrap();
    let before = start.elapsed();
    let start = Instant::now();
    let (new, new_pivots) = c.matrix_rref_polynomial(&m).unwrap().unwrap();
    let after = start.elapsed();
    assert_eq!(old.data, new.data);
    assert_eq!(pivots, new_pivots);
    eprintln!("symbolic 3x4 rref: expression={before:?} domain={after:?}");
    let start = Instant::now();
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
    let before = start.elapsed();
    let start = Instant::now();
    let new = c.matrix_nullspace_polynomial(&m).unwrap().unwrap();
    let after = start.elapsed();
    assert_eq!(old.len(), new.len());
    for (a, b) in old.iter().zip(&new) {
        assert_eq!(a.data, b.data);
    }
    eprintln!("symbolic 3x4 nullspace: expression={before:?} domain={after:?}");
}

#[test]
fn rational_rref_final_normalization_retains_small_expanded_sums() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let inverse = c.div_(&c.one(), &x);
    let matrix = Matrix::new(
        3,
        3,
        vec![
            c.one(),
            c.int(2),
            c.one(),
            c.one(),
            c.zero(),
            inverse.clone(),
            c.zero(),
            c.zero(),
            c.zero(),
        ],
    );
    let (reduced, pivots) = c.matrix_rref_polynomial(&matrix).unwrap().unwrap();
    let half = c.div_(&c.one(), &c.int(2));
    let expected = c.sub_(&half, &c.mul_(vec![half.clone(), inverse]));
    assert_eq!(pivots, vec![0, 1]);
    assert_eq!(reduced.get(1, 2), &expected);
    let generic = c.matrix_rref(&matrix, true).unwrap();
    assert_eq!(reduced.data, generic.0.data);
    assert_eq!(pivots, generic.1);
    for value in [-7, -3, -1, 1, 2, 5, 11] {
        let specialized = Matrix::new(
            3,
            3,
            matrix
                .data
                .iter()
                .map(|entry| c.subs_(entry, &x, &c.int(value)).unwrap())
                .collect(),
        );
        let (rational, rational_pivots) = c.matrix_rref(&specialized, true).unwrap();
        assert_eq!(rational_pivots, pivots);
        for (actual, formal) in rational.data.iter().zip(&reduced.data) {
            assert_eq!(actual, &c.subs_(formal, &x, &c.int(value)).unwrap());
        }
    }
}
