use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::Context;

fn core() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

fn invoke(name: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(name).unwrap();
    op.run(&Ctx::new(core(), &NativeHost), &bind::<&str>(op, args, [])?)
}

fn run(name: &str, args: Vec<Value>) -> Value {
    invoke(name, args).unwrap()
}

fn items(xs: &[i64]) -> Value {
    Value::Tuple(xs.iter().copied().map(Value::int).collect())
}

fn rows(input: &[&[i64]]) -> Value {
    Value::List(input.iter().map(|r| items(r)).collect())
}

fn matrix(input: &[&[i64]]) -> Value {
    run("native.Matrix", vec![rows(input)])
}

fn example() -> Value {
    matrix(&[&[1, 2, 3], &[4, 5, 6]])
}

#[test]
fn test_native_matrix_new() {
    assert!(invoke("native.Matrix", vec![rows(&[&[1, 2], &[3]])]).is_err());
    assert!(invoke("native.Matrix", vec![Value::List(vec![Value::str("12")])]).is_err());
}

#[test]
fn test_native_matrix_multiply() {
    let applied = run(
        "NativeMatrix.__mul__",
        vec![
            matrix(&[&[2, 3]]),
            run("native.Vector", vec![Value::int(7), Value::int(5)]),
        ],
    );
    assert_eq!(
        applied.as_expr(),
        run("native.Vector", vec![Value::int(29)]).as_expr()
    );
    let swap = matrix(&[&[0, 1], &[1, 0]]);
    let product = run(
        "NativeMatrix.__mul__",
        vec![matrix(&[&[1, 2], &[3, 4]]), swap.clone()],
    );
    assert_eq!(product.as_expr(), matrix(&[&[2, 1], &[4, 3]]).as_expr());
    assert!(invoke("NativeMatrix.__mul__", vec![example(), swap]).is_err());
}

#[test]
fn test_native_matrix_rmultiply() {
    let scaled = run("NativeMatrix.__rmul__", vec![example(), Value::int(2)]);
    assert_eq!(
        scaled.as_expr(),
        matrix(&[&[2, 4, 6], &[8, 10, 12]]).as_expr()
    );
}

#[test]
fn test_native_matrix_add() {
    let sum = run("NativeMatrix.__add__", vec![example(), example()]);
    assert_eq!(sum.as_expr(), matrix(&[&[2, 4, 6], &[8, 10, 12]]).as_expr());
    assert!(invoke("NativeMatrix.__add__", vec![example(), Value::int(3)]).is_err());
    assert!(invoke("NativeMatrix.__add__", vec![example(), matrix(&[&[1]])]).is_err());
}

#[test]
fn test_native_matrix_sub() {
    let zero = run("NativeMatrix.__sub__", vec![example(), example()]);
    assert_eq!(zero.as_expr(), matrix(&[&[0, 0, 0], &[0, 0, 0]]).as_expr());
}

#[test]
fn test_native_matrix_neg() {
    let negated = run("NativeMatrix.__neg__", vec![example()]);
    assert_eq!(
        negated.as_expr(),
        matrix(&[&[-1, -2, -3], &[-4, -5, -6]]).as_expr()
    );
}

#[test]
fn test_native_matrix_det() {
    let det = run("NativeMatrix.det", vec![matrix(&[&[1, 2], &[3, 4]])]);
    assert_eq!(det.as_expr(), Some(&core().int(-2)));
    let diagonal = run("NativeMatrix.diagonal", vec![items(&[2, 3, 5])]);
    let det = run("NativeMatrix.det", vec![diagonal]);
    assert_eq!(det.as_expr(), Some(&core().int(30)));
    assert!(invoke("NativeMatrix.det", vec![example()]).is_err());
}

#[test]
fn test_native_matrix_inverse() {
    let a = matrix(&[&[2, 1], &[1, 1]]);
    let inverse = run("NativeMatrix.inverse", vec![a]);
    assert_eq!(inverse.as_expr(), matrix(&[&[1, -1], &[-1, 2]]).as_expr());
    assert!(invoke("NativeMatrix.inverse", vec![matrix(&[&[1, 2], &[2, 4]])]).is_err());
}

#[test]
fn test_native_matrix_trace() {
    let trace = run("NativeMatrix.trace", vec![matrix(&[&[1, 2], &[3, 4]])]);
    assert_eq!(trace.as_expr(), Some(&core().int(5)));
    let identity = run("NativeMatrix.identity", vec![Value::int(1_000_000)]);
    let trace = run("NativeMatrix.trace", vec![identity]);
    assert_eq!(trace.as_expr(), Some(&core().int(1_000_000)));
    assert!(invoke("NativeMatrix.trace", vec![example()]).is_err());
}

#[test]
fn test_native_matrix_adjugate() {
    let adjugate = run("NativeMatrix.adjugate", vec![matrix(&[&[1, 2], &[3, 4]])]);
    assert_eq!(adjugate.as_expr(), matrix(&[&[4, -2], &[-3, 1]]).as_expr());
}

#[test]
fn test_native_matrix_is_invertible() {
    let yes = run(
        "NativeMatrix.is_invertible",
        vec![matrix(&[&[2, 1], &[1, 1]])],
    );
    assert!(matches!(yes, Value::Bool(true)));
    let no = run(
        "NativeMatrix.is_invertible",
        vec![matrix(&[&[1, 2], &[2, 4]])],
    );
    assert!(matches!(no, Value::Bool(false)));
    let wide = run("NativeMatrix.is_invertible", vec![example()]);
    assert!(matches!(wide, Value::Bool(false)));
}

#[test]
fn test_native_matrix_entry() {
    let e = run("NativeMatrix.__getitem__", vec![example(), items(&[1, 2])]);
    assert_eq!(e.as_expr(), Some(&core().int(6)));
}

#[test]
fn test_native_matrix_shape() {
    let Value::Tuple(dims) = run("NativeMatrix.shape", vec![example()]) else {
        panic!("expected a tuple of dimensions");
    };
    assert_eq!(
        dims.iter()
            .map(|i| i.as_int().unwrap().to_i64().unwrap())
            .collect::<Vec<_>>(),
        [2, 3]
    );
}

#[test]
fn test_native_matrix_num_rows() {
    let n = run("NativeMatrix.num_rows", vec![example()]);
    assert_eq!(n.as_int().unwrap().to_i64(), Some(2));
}

#[test]
fn test_native_matrix_num_columns() {
    let n = run("NativeMatrix.num_columns", vec![example()]);
    assert_eq!(n.as_int().unwrap().to_i64(), Some(3));
}

#[test]
fn test_native_matrix_row() {
    let row = run("NativeMatrix.row", vec![example(), Value::int(1)]);
    let expected = run(
        "native.Vector",
        [4, 5, 6].into_iter().map(Value::int).collect(),
    );
    assert_eq!(row.as_expr(), expected.as_expr());
}

#[test]
fn test_native_matrix_column() {
    let col = run("NativeMatrix.column", vec![example(), Value::int(2)]);
    let expected = run(
        "native.Vector",
        [3, 6].into_iter().map(Value::int).collect(),
    );
    assert_eq!(col.as_expr(), expected.as_expr());
}

#[test]
fn test_native_matrix_transpose() {
    let transposed = run("NativeMatrix.T", vec![example()]);
    assert_eq!(
        transposed.as_expr(),
        matrix(&[&[1, 4], &[2, 5], &[3, 6]]).as_expr()
    );
}

#[test]
fn test_native_matrix_conjugate() {
    let i = core().imaginary_unit();
    let a = run(
        "native.Matrix",
        vec![Value::Tuple(vec![Value::Tuple(vec![Value::Expr(
            i.clone(),
        )])])],
    );
    let b = run("NativeMatrix.conjugate", vec![a]);
    let entry = run("NativeMatrix.__getitem__", vec![b, items(&[0, 0])]);
    assert_eq!(entry.as_expr(), Some(&core().neg(&i).unwrap()));
}

#[test]
fn test_native_matrix_from_blocks() {
    let grid = Value::List(vec![
        Value::List(vec![matrix(&[&[1, 2]]), Value::int(0)]),
        Value::List(vec![Value::int(0), matrix(&[&[3]])]),
    ]);
    let blocked = run("NativeMatrix.from_blocks", vec![grid]);
    assert_eq!(
        blocked.as_expr(),
        matrix(&[&[1, 2, 0], &[0, 0, 3]]).as_expr()
    );
}

#[test]
fn test_native_matrix_assemble() {
    let parts = Value::List(vec![
        Value::Tuple(vec![Value::int(1), Value::int(0), matrix(&[&[3, 4]])]),
        items(&[1, 0, -3]),
        items(&[0, 1, 2]),
    ]);
    let assembled = run("NativeMatrix.assemble", vec![items(&[2, 2]), parts]);
    assert_eq!(assembled.as_expr(), matrix(&[&[0, 2], &[0, 4]]).as_expr());
}

#[test]
fn test_native_matrix_identity() {
    let a = run("NativeMatrix.identity", vec![Value::int(1_000_000)]);
    let e = run(
        "NativeMatrix.__getitem__",
        vec![a.clone(), items(&[999_999, 999_999])],
    );
    assert_eq!(e.as_expr(), Some(&core().one()));
    let e = run("NativeMatrix.__getitem__", vec![a, items(&[0, 999_999])]);
    assert_eq!(e.as_expr(), Some(&core().zero()));
}

#[test]
fn test_native_matrix_diagonal() {
    let blocks = Value::List(vec![matrix(&[&[1], &[2]]), Value::int(3)]);
    let diagonal = run("NativeMatrix.diagonal", vec![blocks]);
    assert_eq!(
        diagonal.as_expr(),
        matrix(&[&[1, 0], &[2, 0], &[0, 3]]).as_expr()
    );
}

#[test]
fn test_native_matrix_filled() {
    let tile = rows(&[&[1, 2, 3], &[4, 5, 6]]);
    let a = run("NativeMatrix.filled", vec![tile, items(&[3, 4])]);
    let explicit = matrix(&[&[1, 2, 3, 1], &[4, 5, 6, 4], &[1, 2, 3, 1]]);
    assert_eq!(a.as_expr(), explicit.as_expr());
}

#[test]
fn test_native_matrix_banded() {
    let a = run(
        "NativeMatrix.banded",
        vec![
            items(&[4, 5]),
            Value::Dict(vec![
                (Value::int(1), items(&[2, 0, 0, 4])),
                (Value::int(-1), Value::int(3)),
            ]),
        ],
    );
    let explicit = matrix(&[
        &[0, 2, 0, 0, 0],
        &[3, 0, 0, 0, 0],
        &[0, 3, 0, 0, 0],
        &[0, 0, 3, 0, 4],
    ]);
    assert_eq!(a.as_expr(), explicit.as_expr());
}

#[test]
fn a_symbolic_shape_specializes_to_a_concrete_matrix() {
    use bela_core::assume::Fact;
    let c = core();
    let n = c
        .symbol_with("n", &[(Fact::Integer, true), (Fact::Positive, true)])
        .unwrap();
    let value = run(
        "NativeMatrix.filled",
        vec![
            rows(&[&[1, 2]]),
            Value::Tuple(vec![Value::Expr(n.clone()), Value::int(3)]),
        ],
    );
    let expected = matrix(&[&[1, 2, 1], &[1, 2, 1]]);
    assert_eq!(
        &c.subs(value.as_expr().unwrap(), &n, &c.int(2)).unwrap(),
        expected.as_expr().unwrap()
    );
}

#[test]
fn test_native_matrix_from_formula() {
    let c = core();
    let i = c.int_symbol("i").unwrap();
    let j = c.int_symbol("j").unwrap();
    let body = c.sub(&i, &j).unwrap();
    let lambda = c.lambda_new(&c.tuple_(vec![i, j]), &body).unwrap();
    let matrix_value = run(
        "NativeMatrix.from_formula",
        vec![items(&[2, 3]), Value::Expr(lambda)],
    );
    assert_eq!(
        matrix_value.as_expr(),
        matrix(&[&[0, -1, -2], &[1, 0, -1]]).as_expr()
    );
}

fn entry(matrix: Value, i: i64, j: i64) -> Value {
    run("NativeMatrix.__getitem__", vec![matrix, items(&[i, j])])
}

fn mul(a: Value, b: Value) -> Value {
    run("NativeMatrix.__mul__", vec![a, b])
}

fn factors(class: &str, factor: Value) -> Vec<Value> {
    let Value::Iter(iter) = run(&format!("{class}.__iter__"), vec![factor]) else {
        panic!("expected iterable matrix factors")
    };
    let mut next = iter.lock().unwrap();
    std::iter::from_fn(|| next().unwrap()).collect()
}

#[test]
fn test_matrix_jacobian() {
    let x = core().symbol("jac_x");
    let vector = run(
        "native.Vector",
        vec![Value::Expr(core().pow_(&x, &core().int(2)))],
    );
    let result = run(
        "EuclideanVector.jacobian",
        vec![vector, Value::Tuple(vec![Value::Expr(x.clone())])],
    );
    assert_eq!(
        entry(result, 0, 0).as_expr(),
        Some(&core().mul_(vec![core().int(2), x]))
    );
}

#[test]
fn test_matrix_hessian() {
    let x = core().symbol("hess_x");
    let expression = Value::Expr(core().pow_(&x, &core().int(2)));
    let result = run(
        "Expr.hessian",
        vec![expression, Value::Tuple(vec![Value::Expr(x)])],
    );
    assert_eq!(result.as_expr(), matrix(&[&[2]]).as_expr());
}

#[test]
fn test_matrix_pow() {
    let a = matrix(&[&[0, 1], &[1, 0]]);
    assert_eq!(
        run("NativeMatrix.__pow__", vec![a, Value::int(-2)]).as_expr(),
        matrix(&[&[1, 0], &[0, 1]]).as_expr()
    );
}

#[test]
fn test_matrix_characteristic_polynomial() {
    let a = matrix(&[&[2, 0], &[0, 2]]);
    let p = run(
        "NativeMatrix.characteristic_polynomial",
        vec![a, Value::Expr(core().symbol("matrix_lambda"))],
    );
    assert_eq!(
        run("Polynomial.__call__", vec![p, Value::int(0)]).as_expr(),
        Some(&core().int(4))
    );
}

#[test]
fn test_matrix_minimal_polynomial() {
    let a = matrix(&[&[2, 0], &[0, 2]]);
    let p = run(
        "NativeMatrix.minimal_polynomial",
        vec![a, Value::Expr(core().symbol("matrix_lambda"))],
    );
    assert_eq!(
        run("Polynomial.__call__", vec![p, Value::int(0)]).as_expr(),
        Some(&core().int(-2))
    );
}

#[test]
fn test_matrix_eigenvalues() {
    let values = run(
        "NativeMatrix.eigenvalues",
        vec![matrix(&[&[3, 1], &[0, 3]])],
    );
    let Value::Dict(values) = values else {
        panic!("expected multiplicities")
    };
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].0.as_expr(), Some(&core().int(3)));
    assert_eq!(values[0].1.as_int(), Some(&2.into()));
}

#[test]
fn test_matrix_is_diagonalizable() {
    let a = matrix(&[&[3, 1], &[0, 3]]);
    assert!(matches!(
        run("NativeMatrix.is_diagonalizable", vec![a]),
        Value::Bool(false)
    ));
}

#[test]
fn test_matrix_diagonalize() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let f = factors(
        "NativeDiagonalFactors",
        run("NativeMatrix.diagonalize", vec![a.clone()]),
    );
    assert_eq!(
        mul(a, f[0].clone()).as_expr(),
        mul(f[0].clone(), f[1].clone()).as_expr()
    );
}

#[test]
fn test_matrix_eigenvectors() {
    let a = matrix(&[&[2, 1], &[0, 2]]);
    let Value::List(spaces) = run("NativeMatrix.eigenvectors", vec![a]) else {
        panic!("expected eigenspaces")
    };
    assert_eq!(spaces.len(), 1);
    assert_eq!(
        run("Subspace.dimension", spaces).as_expr(),
        Some(&core().int(1))
    );
}

#[test]
fn test_matrix_jordan_form() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let f = factors(
        "NativeJordanFactors",
        run("NativeMatrix.jordan_form", vec![a.clone()]),
    );
    assert_eq!(
        mul(a, f[0].clone()).as_expr(),
        mul(f[0].clone(), f[1].clone()).as_expr()
    );
}

#[test]
fn test_matrix_lu() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let f = factors("NativeLuFactors", run("NativeMatrix.lu", vec![a.clone()]));
    assert_eq!(
        mul(f[0].clone(), f[1].clone()).as_expr(),
        mul(f[2].clone(), a).as_expr()
    );
}

#[test]
fn test_matrix_qr() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let f = factors("NativeQrFactors", run("NativeMatrix.qr", vec![a.clone()]));
    assert_eq!(mul(f[0].clone(), f[1].clone()).as_expr(), a.as_expr());
}

#[test]
fn test_matrix_cholesky() {
    let a = matrix(&[&[4, 2], &[2, 5]]);
    let lower = run("NativeMatrix.cholesky", vec![a.clone()]);
    assert_eq!(
        mul(lower.clone(), run("NativeMatrix.T", vec![lower])).as_expr(),
        a.as_expr()
    );
}

#[test]
fn test_matrix_norm() {
    let op = find("NativeMatrix.norm").unwrap();
    let a = matrix(&[&[3, 4]]);
    let b = bind(op, vec![a], [("p", Value::int(2))]).unwrap();
    assert_eq!(
        op.run(&Ctx::new(core(), &NativeHost), &b)
            .unwrap()
            .as_expr(),
        Some(&core().int(5))
    );
}

#[test]
fn test_matrix_rank() {
    let a = matrix(&[&[1, 2, 3], &[2, 4, 6]]);
    assert_eq!(
        run("NativeMatrix.rank", vec![a]).as_expr(),
        Some(&core().one())
    );
}

#[test]
fn test_matrix_null_space() {
    let space = run("NativeMatrix.null_space", vec![matrix(&[&[1, 2], &[2, 4]])]);
    let v = run("native.Vector", vec![Value::int(-2), Value::int(1)]);
    assert_eq!(
        run("Subspace.contains", vec![space, v]).as_expr(),
        Some(&core().boolean(true))
    );
}

#[test]
fn test_matrix_column_space() {
    let space = run(
        "NativeMatrix.column_space",
        vec![matrix(&[&[1, 2], &[2, 4]])],
    );
    let v = run("native.Vector", vec![Value::int(6), Value::int(12)]);
    assert_eq!(
        run("Subspace.contains", vec![space, v]).as_expr(),
        Some(&core().boolean(true))
    );
}

#[test]
fn test_matrix_row_space() {
    let space = run("NativeMatrix.row_space", vec![matrix(&[&[1, 2], &[2, 4]])]);
    let v = run("native.Vector", vec![Value::int(7), Value::int(14)]);
    assert_eq!(
        run("Subspace.contains", vec![space, v]).as_expr(),
        Some(&core().boolean(true))
    );
}

#[test]
fn test_matrix_row_reduce() {
    let result = run(
        "NativeMatrix.row_reduce",
        vec![matrix(&[&[0, 2, 4], &[0, 3, 6]])],
    );
    assert_eq!(
        run("RowReduction.matrix", vec![result]).as_expr(),
        matrix(&[&[0, 1, 2], &[0, 0, 0]]).as_expr()
    );
}

#[test]
fn test_qr_orthogonal() {
    let factor = run("NativeMatrix.qr", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        entry(run("NativeQrFactors.orthogonal", vec![factor]), 1, 0).as_expr(),
        Some(&core().int(0))
    );
}

#[test]
fn test_qr_upper() {
    let factor = run("NativeMatrix.qr", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        entry(run("NativeQrFactors.upper", vec![factor]), 0, 1).as_expr(),
        Some(&core().int(1))
    );
}

#[test]
fn test_qr_iter() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let factor = run("NativeMatrix.qr", vec![a.clone()]);
    let f = factors("NativeQrFactors", factor);
    assert_eq!(mul(f[0].clone(), f[1].clone()).as_expr(), a.as_expr());
}

#[test]
fn test_qr_cases() {
    let factor = run("NativeMatrix.qr", vec![matrix(&[&[2, 1], &[0, 3]])]);
    let Value::Tuple(cases) = run("NativeQrFactors.cases", vec![factor.clone()]) else {
        panic!("expected cases")
    };
    let [Value::Tuple(case)] = cases.as_slice() else {
        panic!("expected one case")
    };
    assert!(matches!(&case[0], Value::Bool(true)));
    assert_eq!(case[1].as_expr(), factor.as_expr());
}

#[test]
fn test_qr_generic() {
    let factor = run("NativeMatrix.qr", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        run("NativeQrFactors.generic", vec![factor.clone()]).as_expr(),
        factor.as_expr()
    );
}

#[test]
fn test_qr_when() {
    let factor = run("NativeMatrix.qr", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert!(
        invoke(
            "NativeQrFactors.when",
            vec![factor, Value::Expr(core().boolean(false))]
        )
        .is_err()
    );
}

#[test]
fn test_lu_lower() {
    let factor = run("NativeMatrix.lu", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        entry(run("NativeLuFactors.lower", vec![factor]), 0, 0).as_expr(),
        Some(&core().int(1))
    );
}

#[test]
fn test_lu_upper() {
    let factor = run("NativeMatrix.lu", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        entry(run("NativeLuFactors.upper", vec![factor]), 0, 0).as_expr(),
        Some(&core().int(2))
    );
}

#[test]
fn test_lu_permutation() {
    let factor = run("NativeMatrix.lu", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        entry(run("NativeLuFactors.permutation", vec![factor]), 0, 0).as_expr(),
        Some(&core().int(1))
    );
}

#[test]
fn test_lu_iter() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let factor = run("NativeMatrix.lu", vec![a.clone()]);
    let f = factors("NativeLuFactors", factor);
    assert_eq!(
        mul(f[0].clone(), f[1].clone()).as_expr(),
        mul(f[2].clone(), a).as_expr()
    );
}

#[test]
fn test_lu_cases() {
    let factor = run("NativeMatrix.lu", vec![matrix(&[&[2, 1], &[0, 3]])]);
    let Value::Tuple(cases) = run("NativeLuFactors.cases", vec![factor.clone()]) else {
        panic!("expected cases")
    };
    let [Value::Tuple(case)] = cases.as_slice() else {
        panic!("expected one case")
    };
    assert!(matches!(&case[0], Value::Bool(true)));
    assert_eq!(case[1].as_expr(), factor.as_expr());
}

#[test]
fn test_lu_generic() {
    let factor = run("NativeMatrix.lu", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        run("NativeLuFactors.generic", vec![factor.clone()]).as_expr(),
        factor.as_expr()
    );
}

#[test]
fn test_lu_when() {
    let factor = run("NativeMatrix.lu", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert!(
        invoke(
            "NativeLuFactors.when",
            vec![factor, Value::Expr(core().boolean(false))]
        )
        .is_err()
    );
}

#[test]
fn test_row_reduce_matrix() {
    let factor = run("NativeMatrix.row_reduce", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        run("RowReduction.matrix", vec![factor]).as_expr(),
        matrix(&[&[1, 0], &[0, 1]]).as_expr()
    );
}

#[test]
fn test_row_reduce_pivot_columns() {
    let factor = run("NativeMatrix.row_reduce", vec![matrix(&[&[2, 1], &[0, 3]])]);
    let Value::Tuple(indices) = run("RowReduction.pivot_columns", vec![factor]) else {
        panic!("expected pivots")
    };
    assert_eq!(
        indices
            .iter()
            .map(|v| v.as_int().cloned())
            .collect::<Vec<_>>(),
        vec![Some(0.into()), Some(1.into())]
    );
}

#[test]
fn test_row_reduce_cases() {
    let factor = run("NativeMatrix.row_reduce", vec![matrix(&[&[2, 1], &[0, 3]])]);
    let Value::Tuple(cases) = run("RowReduction.cases", vec![factor.clone()]) else {
        panic!("expected cases")
    };
    let [Value::Tuple(case)] = cases.as_slice() else {
        panic!("expected one case")
    };
    assert!(matches!(&case[0], Value::Bool(true)));
    assert_eq!(case[1].as_expr(), factor.as_expr());
}

#[test]
fn test_row_reduce_generic() {
    let factor = run("NativeMatrix.row_reduce", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        run("RowReduction.generic", vec![factor.clone()]).as_expr(),
        factor.as_expr()
    );
}

#[test]
fn test_row_reduce_when() {
    let factor = run("NativeMatrix.row_reduce", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert!(
        invoke(
            "RowReduction.when",
            vec![factor, Value::Expr(core().boolean(false))]
        )
        .is_err()
    );
}

#[test]
fn test_null_space_basis() {
    let a = matrix(&[&[1, 2], &[2, 4]]);
    let factor = run("NativeMatrix.null_space", vec![a.clone()]);
    let Value::List(basis) = run("Subspace.basis", vec![factor]) else {
        panic!("expected basis")
    };
    assert_eq!(basis.len(), 1);
    assert_eq!(
        mul(a, basis[0].clone()).as_expr(),
        run("native.Vector", vec![Value::int(0), Value::int(0)]).as_expr()
    );
}

#[test]
fn test_null_space_dimension() {
    let factor = run("NativeMatrix.null_space", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        run("Subspace.dimension", vec![factor]).as_expr(),
        Some(&core().zero())
    );
}

#[test]
fn test_null_space_contains() {
    let factor = run("NativeMatrix.null_space", vec![matrix(&[&[2, 1], &[0, 3]])]);
    let vector = run("native.Vector", vec![Value::int(0), Value::int(1)]);
    assert_eq!(
        run("Subspace.contains", vec![factor, vector]).as_expr(),
        Some(&core().boolean(false))
    );
}

#[test]
fn test_null_space_cases() {
    let factor = run("NativeMatrix.null_space", vec![matrix(&[&[2, 1], &[0, 3]])]);
    let Value::Tuple(cases) = run("Subspace.cases", vec![factor.clone()]) else {
        panic!("expected cases")
    };
    let [Value::Tuple(case)] = cases.as_slice() else {
        panic!("expected one case")
    };
    assert!(matches!(&case[0], Value::Bool(true)));
    assert_eq!(case[1].as_expr(), factor.as_expr());
}

#[test]
fn test_null_space_generic() {
    let factor = run("NativeMatrix.null_space", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert_eq!(
        run("Subspace.generic", vec![factor.clone()]).as_expr(),
        factor.as_expr()
    );
}

#[test]
fn test_null_space_when() {
    let factor = run("NativeMatrix.null_space", vec![matrix(&[&[2, 1], &[0, 3]])]);
    assert!(
        invoke(
            "Subspace.when",
            vec![factor, Value::Expr(core().boolean(false))]
        )
        .is_err()
    );
}

#[test]
fn test_eigenvectors_eigenvalue() {
    let a = matrix(&[&[3, 1], &[0, 3]]);
    let Value::List(mut values) = run("NativeMatrix.eigenvectors", vec![a]) else {
        panic!("expected eigenspaces")
    };
    let factor = values.pop().unwrap();
    assert_eq!(
        run("Eigenspace.eigenvalue", vec![factor]).as_expr(),
        Some(&core().int(3))
    );
}

#[test]
fn test_eigenvectors_algebraic_multiplicity() {
    let a = matrix(&[&[3, 1], &[0, 3]]);
    let Value::List(mut values) = run("NativeMatrix.eigenvectors", vec![a]) else {
        panic!("expected eigenspaces")
    };
    let factor = values.pop().unwrap();
    assert_eq!(
        run("Eigenspace.algebraic_multiplicity", vec![factor]).as_expr(),
        Some(&core().int(2))
    );
}

#[test]
fn test_diagonalize_eigenvector_matrix() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let factor = run("NativeMatrix.diagonalize", vec![a.clone()]);
    let p = run(
        "NativeDiagonalFactors.eigenvector_matrix",
        vec![factor.clone()],
    );
    let d = run("NativeDiagonalFactors.diagonal_matrix", vec![factor]);
    assert_eq!(mul(a, p.clone()).as_expr(), mul(p, d).as_expr());
}

#[test]
fn test_diagonalize_diagonal_matrix() {
    let factor = run(
        "NativeMatrix.diagonalize",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    assert_eq!(
        entry(
            run("NativeDiagonalFactors.diagonal_matrix", vec![factor]),
            1,
            0
        )
        .as_expr(),
        Some(&core().int(0))
    );
}

#[test]
fn test_diagonalize_iter() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let factor = run("NativeMatrix.diagonalize", vec![a.clone()]);
    let f = factors("NativeDiagonalFactors", factor);
    assert_eq!(
        mul(a, f[0].clone()).as_expr(),
        mul(f[0].clone(), f[1].clone()).as_expr()
    );
}

#[test]
fn test_diagonalize_cases() {
    let factor = run(
        "NativeMatrix.diagonalize",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    let Value::Tuple(cases) = run("NativeDiagonalFactors.cases", vec![factor.clone()]) else {
        panic!("expected cases")
    };
    let [Value::Tuple(case)] = cases.as_slice() else {
        panic!("expected one case")
    };
    assert!(matches!(&case[0], Value::Bool(true)));
    assert_eq!(case[1].as_expr(), factor.as_expr());
}

#[test]
fn test_diagonalize_generic() {
    let factor = run(
        "NativeMatrix.diagonalize",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    assert_eq!(
        run("NativeDiagonalFactors.generic", vec![factor.clone()]).as_expr(),
        factor.as_expr()
    );
}

#[test]
fn test_diagonalize_when() {
    let factor = run(
        "NativeMatrix.diagonalize",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    assert!(
        invoke(
            "NativeDiagonalFactors.when",
            vec![factor, Value::Expr(core().boolean(false))]
        )
        .is_err()
    );
}

#[test]
fn test_jordan_form_iter() {
    let a = matrix(&[&[2, 1], &[0, 3]]);
    let factor = run("NativeMatrix.jordan_form", vec![a.clone()]);
    let f = factors("NativeJordanFactors", factor);
    assert_eq!(
        mul(a, f[0].clone()).as_expr(),
        mul(f[0].clone(), f[1].clone()).as_expr()
    );
}

#[test]
fn test_jordan_form_cases() {
    let factor = run(
        "NativeMatrix.jordan_form",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    let Value::Tuple(cases) = run("NativeJordanFactors.cases", vec![factor.clone()]) else {
        panic!("expected cases")
    };
    let [Value::Tuple(case)] = cases.as_slice() else {
        panic!("expected one case")
    };
    assert!(matches!(&case[0], Value::Bool(true)));
    assert_eq!(case[1].as_expr(), factor.as_expr());
}

#[test]
fn test_jordan_form_generic() {
    let factor = run(
        "NativeMatrix.jordan_form",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    assert_eq!(
        run("NativeJordanFactors.generic", vec![factor.clone()]).as_expr(),
        factor.as_expr()
    );
}

#[test]
fn test_jordan_form_when() {
    let factor = run(
        "NativeMatrix.jordan_form",
        vec![matrix(&[&[2, 1], &[0, 3]])],
    );
    assert!(
        invoke(
            "NativeJordanFactors.when",
            vec![factor, Value::Expr(core().boolean(false))]
        )
        .is_err()
    );
}

#[test]
fn test_matrix_apply_each() {
    use bela_core::raw::FunctionRef;
    let result = run(
        "NativeMatrix.apply_each",
        vec![
            matrix(&[&[-2, 7], &[1, -3]]),
            Value::Function(FunctionRef::Builtin(bela_core::Func::Abs)),
        ],
    );
    assert_eq!(result.as_expr(), matrix(&[&[2, 7], &[1, 3]]).as_expr());
}
