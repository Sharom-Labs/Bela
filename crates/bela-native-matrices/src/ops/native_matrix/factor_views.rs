//! Table views of factorization and linear-space data from the matrix owner.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_matrix::native::{self, Head, parts};

const SELF: crate::op::Param = pos("self", Ty::Basic);

macro_rules! record_method {
    ($op:ident, $class:literal, $view:literal, $name:literal, $params:expr, $run:expr) => {
        pub static $op: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy_bela.ext.native.", $view, ".", $name),
            $class,
            $params,
            Ty::Any,
            $run,
        );
    };
}

fn record_field(c: &Ctx<'_>, a: &Args, kind: Head, index: usize) -> Result<Expr> {
    let value = a.expr(c, 0)?;
    match parts(&value) {
        Some((actual, args)) if actual == kind => args
            .get(index)
            .cloned()
            .ok_or_else(|| Error::Type("malformed matrix result".into()).into()),
        _ => Err(Error::Type("incorrect matrix result type".into()).into()),
    }
}

macro_rules! field {
    ($op:ident, $class:literal, $view:literal, $kind:ident, $name:literal, $index:literal) => {
        record_method!($op, $class, $view, $name, &[SELF], |c, a| Ok(Value::Expr(
            record_field(c, a, Head::$kind, $index)?
        )));
    };
}

fn factor_iter(c: &Ctx<'_>, a: &Args, kind: Head) -> Result<Value> {
    let value = a.expr(c, 0)?;
    let Some((actual, factors)) = parts(&value) else {
        return Err(Error::Type("expected native matrix factors".into()).into());
    };
    if actual != kind {
        return Err(Error::Type("incorrect matrix factorization type".into()).into());
    }
    let mut items = factors.to_vec().into_iter().map(Value::Expr);
    Ok(Value::iter(move || Ok(items.next())))
}

// The exact-rational result producers below have one unconditional case.
macro_rules! single_case {
    ($cases:ident, $generic:ident, $when:ident, $class:literal, $view:literal) => {
        record_method!($cases, $class, $view, "cases", &[SELF], |c, a| Ok(
            Value::Tuple(vec![Value::Tuple(vec![
                Value::Bool(true),
                Value::Expr(a.expr(c, 0)?)
            ])])
        ));
        record_method!($generic, $class, $view, "generic", &[SELF], |c, a| Ok(
            Value::Expr(a.expr(c, 0)?)
        ));
        record_method!(
            $when,
            $class,
            $view,
            "when",
            &[SELF, pos("condition", Ty::Expr)],
            |c, a| {
                if a.expr(c, 1)? == c.core.boolean(false) {
                    return Err(
                        Error::InvalidArgument("no matrix case satisfies false".into()).into(),
                    );
                }
                Ok(Value::Expr(a.expr(c, 0)?))
            }
        );
    };
}

field!(
    ORTHOGONAL,
    "NativeQrFactors",
    "_QrFactors",
    QrFactors,
    "orthogonal",
    0
);
field!(
    UPPER,
    "NativeQrFactors",
    "_QrFactors",
    QrFactors,
    "upper",
    1
);
record_method!(
    ITER,
    "NativeQrFactors",
    "_QrFactors",
    "__iter__",
    &[SELF],
    |c, a| factor_iter(c, a, Head::QrFactors)
);
single_case!(CASES, GENERIC, WHEN, "NativeQrFactors", "_QrFactors");

field!(
    LU_LOWER,
    "NativeLuFactors",
    "_LuFactors",
    LuFactors,
    "lower",
    0
);
field!(
    LU_UPPER,
    "NativeLuFactors",
    "_LuFactors",
    LuFactors,
    "upper",
    1
);
field!(
    LU_PERMUTATION,
    "NativeLuFactors",
    "_LuFactors",
    LuFactors,
    "permutation",
    2
);
record_method!(
    LU_ITER,
    "NativeLuFactors",
    "_LuFactors",
    "__iter__",
    &[SELF],
    |c, a| factor_iter(c, a, Head::LuFactors)
);
single_case!(
    LU_CASES,
    LU_GENERIC,
    LU_WHEN,
    "NativeLuFactors",
    "_LuFactors"
);

field!(
    ROW_MATRIX,
    "RowReduction",
    "RowReduction",
    RowReduction,
    "matrix",
    0
);
record_method!(
    ROW_PIVOTS,
    "RowReduction",
    "RowReduction",
    "pivot_columns",
    &[SELF],
    |c, a| {
        let indices = record_field(c, a, Head::RowReduction, 1)?;
        let pivots = indices
            .args()
            .iter()
            .map(|index| match index.as_number() {
                Some(bela_core::Number::Integer(i)) => Ok(Value::Int(i.clone())),
                _ => Err(Error::Type("expected an integer pivot index".into()).into()),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Tuple(pivots))
    }
);
single_case!(
    ROW_CASES,
    ROW_GENERIC,
    ROW_WHEN,
    "RowReduction",
    "RowReduction"
);

fn basis(value: &Expr) -> Result<&[Expr]> {
    native::basis(value).ok_or_else(|| Error::Type("expected a subspace".into()).into())
}
record_method!(
    SPACE_BASIS,
    "Subspace",
    "Subspace",
    "basis",
    &[SELF],
    |c, a| {
        Ok(Value::List(
            basis(&a.expr(c, 0)?)?
                .iter()
                .cloned()
                .map(Value::Expr)
                .collect(),
        ))
    }
);
record_method!(
    SPACE_DIMENSION,
    "Subspace",
    "Subspace",
    "dimension",
    &[SELF],
    |c, a| { Ok(Value::Expr(c.core.int(basis(&a.expr(c, 0)?)?.len() as i64))) }
);
record_method!(
    SPACE_CONTAINS,
    "Subspace",
    "Subspace",
    "contains",
    &[SELF, pos("v", Ty::Basic)],
    |c, a| {
        let coordinates = bela_vector_core::components(c.core, &a.expr(c, 1)?)?;
        Ok(Value::Expr(native::space_contains(
            c.core,
            &a.expr(c, 0)?,
            coordinates,
        )?))
    }
);
single_case!(
    SPACE_CASES,
    SPACE_GENERIC,
    SPACE_WHEN,
    "Subspace",
    "Subspace"
);

pub static EIGENVALUE: Op = Op::method(
    "Eigenspace.eigenvalue",
    "sympy_bela.ext.native.Eigenspace.eigenvalue",
    "Eigenspace",
    &[SELF],
    Ty::Expr,
    |c, a| Ok(Value::Expr(record_field(c, a, Head::Eigenspace, 2)?)),
);
pub static MULTIPLICITY: Op = Op::method(
    "Eigenspace.algebraic_multiplicity",
    "sympy_bela.ext.native.Eigenspace.algebraic_multiplicity",
    "Eigenspace",
    &[SELF],
    Ty::Expr,
    |c, a| Ok(Value::Expr(record_field(c, a, Head::Eigenspace, 3)?)),
);

field!(
    DIAG_P,
    "NativeDiagonalFactors",
    "_DiagonalFactors",
    DiagonalFactors,
    "eigenvector_matrix",
    0
);
field!(
    DIAG_D,
    "NativeDiagonalFactors",
    "_DiagonalFactors",
    DiagonalFactors,
    "diagonal_matrix",
    1
);
record_method!(
    DIAG_ITER,
    "NativeDiagonalFactors",
    "_DiagonalFactors",
    "__iter__",
    &[SELF],
    |c, a| factor_iter(c, a, Head::DiagonalFactors)
);
single_case!(
    DIAG_CASES,
    DIAG_GENERIC,
    DIAG_WHEN,
    "NativeDiagonalFactors",
    "_DiagonalFactors"
);

record_method!(
    JORDAN_ITER,
    "NativeJordanFactors",
    "_JordanFactors",
    "__iter__",
    &[SELF],
    |c, a| factor_iter(c, a, Head::JordanFactors)
);
single_case!(
    JORDAN_CASES,
    JORDAN_GENERIC,
    JORDAN_WHEN,
    "NativeJordanFactors",
    "_JordanFactors"
);
