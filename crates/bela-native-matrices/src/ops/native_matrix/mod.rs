//! Shared operations on the native immutable matrix.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Items, Op, Result, Value};
use num_traits::{Signed, ToPrimitive};
use bela_core::{Error, Expr, Number};
use bela_matrix::native as m;
use bela_native_matrix_support::matrix_support::{is_matrix_base, matrix_of};
use bela_vector_core as v;

fn expr(result: bela_core::Result<Expr>) -> Result<Value> {
    bela_printing::install_native_matrix();
    Ok(Value::Expr(result?))
}

pub static MATRIX: Op = Op::function(
    "native.Matrix",
    "sympy_bela.ext.native.Matrix",
    &[pos("rows", Ty::Any)],
    Ty::Basic,
    construct,
);

fn sequence_items(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    if c.host.builtin_type_is(value, "str", false)?
        || c.host.builtin_type_is(value, "bytes", false)?
    {
        return Ok(None);
    }
    Ok(match c.items(value)? {
        Some(Items::Sequence(items)) => Some(items),
        _ => None,
    })
}

fn explicit_matrix(c: &Ctx<'_>, input: &Value) -> Result<Option<Expr>> {
    if let Some(value) = input.as_expr().filter(|e| m::is_matrix(e)) {
        Ok(Some(c.core.import(value)?))
    } else if let Some(value) = input
        .as_expr()
        .filter(|e| bela_core::matrix_node::explicit_kind(e).is_some())
    {
        Ok(Some(m::from_dialect(c.core, &c.core.import(value)?)?))
    } else if is_matrix_base(c, input) {
        Ok(Some(m::from_matrix(c.core, matrix_of(c, input)?)?))
    } else {
        Ok(None)
    }
}

fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    bela_printing::install_native_matrix();
    if let Some(value) = explicit_matrix(c, &input)? {
        return Ok(Value::Expr(value));
    }
    if let Some(rows) = sequence_items(c, &input)? {
        let rows = rows
            .iter()
            .map(|row| {
                let Some(items) = sequence_items(c, row)? else {
                    return Err(Error::Type("Matrix expects a sequence of rows".into()).into());
                };
                items
                    .iter()
                    .map(|item| c.sympify_expr(item))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<_>>()?;
        return expr(m::from_rows(c.core, rows));
    }
    Err(Error::Type("Matrix expects rectangular rows or an explicit matrix".into()).into())
}

const SELF: crate::op::Param = pos("self", Ty::Basic);
macro_rules! method {
    ($op:ident, $name:literal, $params:expr, $result:ident, $run:expr) => {
        pub static $op: Op = Op::method(
            concat!("NativeMatrix.", $name),
            concat!("sympy_bela.ext.native.Matrix.", $name),
            "NativeMatrix",
            $params,
            Ty::$result,
            $run,
        );
    };
}
fn index(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    usize::try_from(c.index(value, "matrix index")?)
        .map_err(|_| Error::Index("matrix index must be nonnegative".into()).into())
}
/// Normalized, bounded coordinates; do not allocate a range for a slice of
/// a large structured matrix before the result's entry limit is checked.
struct Axis {
    start: i128,
    step: i128,
    len: usize,
}

impl Axis {
    fn read(c: &Ctx<'_>, key: &Value, size: usize) -> Result<Self> {
        if let Value::Slice(slice) = key {
            let (start, stop, step) = slice.indices(c, &size.into())?;
            let span = if step.is_negative() {
                &start - &stop
            } else {
                &stop - &start
            };
            let len = if span.is_positive() {
                ((span - 1usize) / step.abs() + 1usize)
                    .to_usize()
                    .expect("bounded by the axis size")
            } else {
                0
            };
            return Ok(Self {
                start: start.to_i128().expect("bounded by the axis size"),
                step: if len < 2 {
                    0
                } else {
                    step.to_i128().expect("bounded by the axis size")
                },
                len,
            });
        }
        let at = index(c, key)?;
        if at >= size {
            return Err(Error::Index("matrix index out of bounds".into()).into());
        }
        Ok(Self {
            start: at as i128,
            step: 0,
            len: 1,
        })
    }

    fn at(&self, k: usize) -> usize {
        (self.start + self.step * k as i128) as usize
    }
}

method!(
    ENTRY,
    "__getitem__",
    &[SELF, pos("index", Ty::Any)],
    Expr,
    |c, a| {
        let key = a.value(1);
        let Some(indices) = sequence_items(c, &key)? else {
            return Err(Error::Type("use A[i, j] to index a matrix".into()).into());
        };
        let [i, j] = indices.as_slice() else {
            return Err(Error::Type("use A[i, j] to index a matrix".into()).into());
        };
        let matrix = a.expr(c, 0)?;
        if matches!(i, Value::Slice(_)) || matches!(j, Value::Slice(_)) {
            let (rows, cols) = m::shape(c.core, &matrix)?;
            let rows = Axis::read(c, i, rows)?;
            let cols = Axis::read(c, j, cols)?;
            return expr(m::tabulate(c.core, (rows.len, cols.len), |i, j| {
                m::entry(c.core, &matrix, rows.at(i), cols.at(j))
            }));
        }
        expr(m::entry(c.core, &matrix, index(c, i)?, index(c, j)?))
    }
);
fn dimension_value(e: Expr) -> Value {
    match e.as_number() {
        Some(Number::Integer(n)) => Value::Int(n.clone()),
        _ => Value::Expr(e),
    }
}
method!(SHAPE, "shape", &[SELF], Any, |c, a| {
    let (rows, cols) = m::dimensions(c.core, &a.expr(c, 0)?)?;
    Ok(Value::Tuple(vec![
        dimension_value(rows),
        dimension_value(cols),
    ]))
});
method!(ROWS, "num_rows", &[SELF], Any, |c, a| {
    Ok(dimension_value(m::dimensions(c.core, &a.expr(c, 0)?)?.0))
});
method!(COLUMNS, "num_columns", &[SELF], Any, |c, a| {
    Ok(dimension_value(m::dimensions(c.core, &a.expr(c, 0)?)?.1))
});
method!(ROW, "row", &[SELF, pos("i", Ty::Int)], Basic, |c, a| {
    expr(v::vector(
        c.core,
        m::row(c.core, &a.expr(c, 0)?, index(c, &a.value(1))?)?,
    ))
});
method!(
    COLUMN,
    "column",
    &[SELF, pos("j", Ty::Int)],
    Basic,
    |c, a| {
        expr(v::vector(
            c.core,
            m::column(c.core, &a.expr(c, 0)?, index(c, &a.value(1))?)?,
        ))
    }
);
method!(
    APPLY_EACH,
    "apply_each",
    &[SELF, pos("f", Ty::Any)],
    Basic,
    |c, a| {
        let matrix = a.expr(c, 0)?;
        let shape = m::shape(c.core, &matrix)?;
        let f = a.value(1);
        if !c.host.is_callable(&f) {
            return Err(Error::Type("apply_each needs a scalar callable".into()).into());
        }
        expr(m::tabulate(c.core, shape, |i, j| {
            let entry = m::entry(c.core, &matrix, i, j)?;
            let argument = vec![Value::Expr(entry)];
            let value = c
                .host
                .call_native_view(&f, argument)
                .map_err(crate::NativeError::into_core)?;
            c.sympify_expr(&value)
                .map_err(crate::NativeError::into_core)
        }))
    }
);

fn differentiation_variables(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    if let Some(e) = value.as_expr().filter(|e| v::is_vector(e)) {
        return Ok(v::components(c.core, &c.core.import(e)?)?);
    }
    require_sequence(
        c,
        value,
        "expected a vector symbol or sequence of variables",
    )?
    .iter()
    .map(|v| c.sympify_expr(v))
    .collect()
}
pub static JACOBIAN: Op = Op::method(
    "EuclideanVector.jacobian",
    "sympy_bela.ext.native.Vector.jacobian",
    "EuclideanVector",
    &[SELF, pos("x", Ty::Any)],
    Ty::Basic,
    |c, a| {
        expr(m::jacobian(
            c.core,
            v::components(c.core, &a.expr(c, 0)?)?,
            differentiation_variables(c, &a.value(1))?,
        ))
    },
);
pub static HESSIAN: Op = Op::method(
    "Expr.hessian",
    "sympy_bela.Expression.hessian",
    "Expr",
    &[SELF, pos("x", Ty::Any)],
    Ty::Basic,
    |c, a| {
        expr(m::hessian(
            c.core,
            &a.expr(c, 0)?,
            &differentiation_variables(c, &a.value(1))?,
        ))
    },
);
method!(TRANSPOSE, "T", &[SELF], Basic, |c, a| expr(m::transpose(
    c.core,
    &a.expr(c, 0)?
)));
method!(CONJUGATE, "conjugate", &[SELF], Basic, |c, a| expr(
    m::conjugate(c.core, &a.expr(c, 0)?)
));

/// The scalar in `k * A` or `A * k`, or `None` for anything else.
fn scalar_factor(c: &Ctx<'_>, value: &Value) -> Result<Option<Expr>> {
    Ok(match value {
        Value::Int(_) | Value::Float(_) => Some(c.sympify_expr(value)?),
        Value::Expr(e)
            if bela_core::build::logic::is_expr(e)
                && !bela_core::matrix_node::is_matrix(e)
                && !m::is_matrix(e)
                && !v::is_vector(e)
                && !v::is_point(e)
                && !v::transforms::is_transform(e) =>
        {
            Some(c.core.import(e)?)
        }
        _ => None,
    })
}

fn points_error() -> Error {
    Error::Type(
        "a matrix applies to vectors, not points; move points with a transform, \
         AffineTransform(linear=A, translation=t)"
            .into(),
    )
}

method!(
    MULTIPLY,
    "__mul__",
    &[SELF, pos("other", Ty::Any)],
    Any,
    |c, a| {
        let left = a.expr(c, 0)?;
        let right = a.value(1);
        if let Some(right) = explicit_matrix(c, &right)? {
            return expr(m::multiply(c.core, &left, &right));
        }
        if let Value::Expr(e) = &right {
            if v::is_vector(e) && !v::transforms::is_covector(e) {
                let dense = m::to_dense(c.core, &left)?;
                return expr(v::transform(c.core, &dense, &c.core.import(e)?));
            }
            if v::is_point(e) {
                return Err(points_error().into());
            }
        }
        match scalar_factor(c, &right)? {
            Some(k) => expr(m::scale(c.core, &k, &left, false)),
            None => Ok(Value::NotImplemented),
        }
    }
);
method!(
    RMULTIPLY,
    "__rmul__",
    &[SELF, pos("other", Ty::Any)],
    Any,
    |c, a| {
        let right = a.expr(c, 0)?;
        let left = a.value(1);
        if let Some(left) = explicit_matrix(c, &left)? {
            return expr(m::multiply(c.core, &left, &right));
        }
        if let Value::Expr(e) = &left
            && (v::is_vector(e) || v::is_point(e))
        {
            return Err(
                Error::Type("bela applies matrices on the left: write A * v".into()).into(),
            );
        }
        match scalar_factor(c, &left)? {
            Some(k) => expr(m::scale(c.core, &k, &right, true)),
            None => Ok(Value::NotImplemented),
        }
    }
);

fn sum(c: &Ctx<'_>, a: &Args, subtract: bool) -> Result<Value> {
    let left = a.expr(c, 0)?;
    let right = a.value(1);
    if let Some(right) = explicit_matrix(c, &right)? {
        return expr(m::add(c.core, &left, &right, subtract));
    }
    if scalar_factor(c, &right)?.is_some() {
        return Err(Error::Type(
            "a matrix and a scalar don't add: write A + k * Matrix.identity(n), or use \
             A.apply_each(f)"
                .into(),
        )
        .into());
    }
    Ok(Value::NotImplemented)
}

method!(
    ADD,
    "__add__",
    &[SELF, pos("other", Ty::Any)],
    Any,
    |c, a| sum(c, a, false)
);
method!(
    SUBTRACT,
    "__sub__",
    &[SELF, pos("other", Ty::Any)],
    Any,
    |c, a| sum(c, a, true)
);
method!(NEGATE, "__neg__", &[SELF], Basic, |c, a| expr(m::negate(
    c.core,
    &a.expr(c, 0)?
)));
method!(
    POWER,
    "__pow__",
    &[SELF, pos("n", Ty::Int)],
    Basic,
    |c, a| {
        let a0 = a.expr(c, 0)?;
        let n = c.index(&a.value(1), "matrix exponent")?;
        Ok(Value::Expr(
            m::power(c.core, &a0, n).map_err(|e| singular(c, e))?,
        ))
    }
);
fn polynomial_result(c: &Ctx<'_>, x: Expr, polynomial: Expr) -> Result<Value> {
    use bela_native_polys::ops::polynomial::{Floor, POLYNOMIAL, make};
    let result = make(c.core, polynomial, [x].into(), Floor::Integers)?;
    if POLYNOMIAL.get(&result).is_none() {
        return Err(
            Error::Unsupported("matrix polynomial has unsupported coefficients".into()).into(),
        );
    }
    Ok(result)
}
method!(
    CHARACTERISTIC_POLYNOMIAL,
    "characteristic_polynomial",
    &[SELF, pos("x", Ty::Expr)],
    Any,
    |c, a| {
        let x = a.expr(c, 1)?;
        let polynomial = m::characteristic_polynomial(c.core, &a.expr(c, 0)?, &x)?;
        polynomial_result(c, x, polynomial)
    }
);
method!(
    MINIMAL_POLYNOMIAL,
    "minimal_polynomial",
    &[SELF, pos("x", Ty::Expr)],
    Any,
    |c, a| {
        let x = a.expr(c, 1)?;
        let polynomial = m::minimal_polynomial(c.core, &a.expr(c, 0)?, &x)?;
        polynomial_result(c, x, polynomial)
    }
);
method!(EIGENVALUES, "eigenvalues", &[SELF], Any, |c, a| {
    Ok(Value::Dict(
        m::eigenvalues(c.core, &a.expr(c, 0)?)?
            .into_iter()
            .map(|(value, count)| (Value::Expr(value), Value::int(count as i64)))
            .collect(),
    ))
});
method!(
    IS_DIAGONALIZABLE,
    "is_diagonalizable",
    &[SELF],
    Any,
    |c, a| {
        Ok(match m::is_diagonalizable(c.core, &a.expr(c, 0)?)? {
            Some(answer) => Value::Bool(answer),
            None => bela_native_base::unknown::value(
                "whether the matrix has a complete eigenbasis",
                None,
            ),
        })
    }
);
method!(DIAGONALIZE, "diagonalize", &[SELF], Basic, |c, a| {
    if let Some(factors) = m::diagonalize(c.core, &a.expr(c, 0)?)? {
        return expr(Ok(factors));
    }
    Err(crate::NativeError::raised(
        c,
        "sympy_bela",
        "NotDiagonalizableError",
        vec![Value::str("matrix has no complete eigenbasis")],
    ))
});
method!(EIGENVECTORS, "eigenvectors", &[SELF], Any, |c, a| {
    let e = m::eigenspaces(c.core, &a.expr(c, 0)?)?;
    let mut values = Vec::with_capacity(e.len());
    for space in e {
        let basis = space
            .space
            .basis
            .iter()
            .map(|coords| v::vector(c.core, coords.clone()))
            .collect::<bela_core::Result<_>>()?;
        values.push(Value::Expr(space.with_basis(c.core, basis)?));
    }
    Ok(Value::List(values))
});
method!(JORDAN_FORM, "jordan_form", &[SELF], Basic, |c, a| {
    expr(m::jordan_form(c.core, &a.expr(c, 0)?))
});
method!(DET, "det", &[SELF], Expr, |c, a| expr(m::det(
    c.core,
    &a.expr(c, 0)?
)));
/// The native name for a provably singular matrix (design: `A.inverse()`
/// raises `SingularMatrixError`, a `ValueError`).
fn singular(c: &Ctx<'_>, error: bela_core::Error) -> crate::NativeError {
    match error {
        Error::NonInvertible(message) => crate::NativeError::raised(
            c,
            "sympy_bela",
            "SingularMatrixError",
            vec![Value::str(&message)],
        ),
        other => other.into(),
    }
}

method!(INVERSE, "inverse", &[SELF], Basic, |c, a| {
    let matrix = a.expr(c, 0)?;
    m::inverse(c.core, &matrix)
        .map(Value::Expr)
        .map_err(|e| singular(c, e))
});
mod factor_views;
use factor_views::*;
method!(LU, "lu", &[SELF], Basic, |c, a| {
    expr(m::lu(c.core, &a.expr(c, 0)?))
});
method!(QR, "qr", &[SELF], Basic, |c, a| {
    expr(m::qr(c.core, &a.expr(c, 0)?))
});
method!(CHOLESKY, "cholesky", &[SELF], Basic, |c, a| {
    expr(m::cholesky(c.core, &a.expr(c, 0)?))
});
method!(TRACE, "trace", &[SELF], Expr, |c, a| expr(m::trace(
    c.core,
    &a.expr(c, 0)?
)));
method!(ADJUGATE, "adjugate", &[SELF], Basic, |c, a| expr(
    m::adjugate(c.core, &a.expr(c, 0)?)
));
method!(
    NORM,
    "norm",
    &[SELF, crate::op::kwonly_required("p", Ty::Expr)],
    Expr,
    |c, a| { expr(m::norm(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?)) }
);
method!(
    RANK,
    "rank",
    &[
        SELF,
        crate::op::kwonly("budget", Ty::Any, crate::op::Lit::None)
    ],
    Expr,
    |c, a| {
        use bela_native_core_ops::ops::patterns::budget::budget;
        let budget = budget(c, &a.value(1))?;
        let started = std::time::Instant::now();
        let mut work = budget.work.unwrap_or(4096);
        expr(m::rank(c.core, &a.expr(c, 0)?, || {
            if work == 0 || budget.time.is_some_and(|limit| started.elapsed() >= limit) {
                bela_core::interrupt::note_cut_short();
                return Err(Error::Unsupported("matrix rank budget exhausted".into()));
            }
            work -= 1;
            Ok(())
        }))
    }
);
fn space(c: &Ctx<'_>, data: m::Space) -> Result<Value> {
    let basis = data
        .basis
        .iter()
        .map(|coords| v::vector(c.core, coords.clone()))
        .collect::<bela_core::Result<_>>()?;
    expr(data.with_basis(c.core, basis))
}
method!(NULL_SPACE, "null_space", &[SELF], Basic, |c, a| {
    space(c, m::null_space(c.core, &a.expr(c, 0)?)?)
});
method!(COLUMN_SPACE, "column_space", &[SELF], Basic, |c, a| {
    space(c, m::column_space(c.core, &a.expr(c, 0)?)?)
});
method!(ROW_SPACE, "row_space", &[SELF], Basic, |c, a| {
    space(c, m::row_space(c.core, &a.expr(c, 0)?)?)
});
method!(ROW_REDUCE, "row_reduce", &[SELF], Basic, |c, a| {
    expr(m::row_reduce(c.core, &a.expr(c, 0)?))
});
method!(IS_INVERTIBLE, "is_invertible", &[SELF], Any, |c, a| Ok(
    match m::is_invertible(c.core, &a.expr(c, 0)?)? {
        Some(answer) => Value::Bool(answer),
        None => bela_native_base::unknown::value(
            "whether the matrix is invertible (det(A) != 0)",
            None
        ),
    }
));

fn matrix_or_scalar(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Some(matrix) = explicit_matrix(c, value)? {
        Ok(matrix)
    } else {
        c.sympify_expr(value)
    }
}

fn require_sequence(c: &Ctx<'_>, value: &Value, message: &str) -> Result<Vec<Value>> {
    sequence_items(c, value)?.ok_or_else(|| Error::Type(message.into()).into())
}

pub static FROM_BLOCKS: Op = Op::method(
    "NativeMatrix.from_blocks",
    "sympy_bela.ext.native.Matrix.from_blocks",
    "NativeMatrix",
    &[pos("rows", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let rows = require_sequence(c, &a.value(0), "from_blocks expects a grid of blocks")?;
        let grid = rows
            .iter()
            .map(|r| {
                require_sequence(c, r, "from_blocks expects a grid of blocks")?
                    .iter()
                    .map(|value| matrix_or_scalar(c, value))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        expr(m::from_blocks(c.core, &grid))
    },
)
.staticmethod();

fn shape_exprs(c: &Ctx<'_>, shape: Value) -> Result<(Expr, Expr)> {
    let error = || Error::Type("shape must be a (rows, columns) tuple".into());
    let Value::Tuple(values) = shape else {
        return Err(error().into());
    };
    let [rows, cols] = values.as_slice() else {
        return Err(error().into());
    };
    Ok((c.sympify_expr(rows)?, c.sympify_expr(cols)?))
}

pub static ASSEMBLE: Op = Op::method(
    "NativeMatrix.assemble",
    "sympy_bela.ext.native.Matrix.assemble",
    "NativeMatrix",
    &[pos("shape", Ty::Any), pos("parts", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let (rows, cols) = shape_exprs(c, a.value(0))?;
        let shape = m::validate_shape(c.core, (&rows, &cols))?.ok_or_else(|| {
            Error::Unsupported("assembly needs concrete matrix dimensions".into())
        })?;
        let parts = require_sequence(
            c,
            &a.value(1),
            "parts must contain (row, column, value) contributions",
        )?;
        let parts = parts
            .iter()
            .map(|part| {
                let part =
                    require_sequence(c, part, "expected a (row, column, value) contribution")?;
                let [i, j, value] = part.as_slice() else {
                    return Err(
                        Error::Type("expected a (row, column, value) contribution".into()).into(),
                    );
                };
                Ok((index(c, i)?, index(c, j)?, matrix_or_scalar(c, value)?))
            })
            .collect::<Result<_>>()?;
        expr(m::assemble(c.core, shape, parts))
    },
)
.staticmethod();

pub static IDENTITY: Op = Op::method(
    "NativeMatrix.identity",
    "sympy_bela.ext.native.Matrix.identity",
    "NativeMatrix",
    &[pos("n", Ty::Expr)],
    Ty::Basic,
    |c, a| expr(m::identity_sized(c.core, &a.expr(c, 0)?)),
)
.staticmethod();

pub static DIAGONAL: Op = Op::method(
    "NativeMatrix.diagonal",
    "sympy_bela.ext.native.Matrix.diagonal",
    "NativeMatrix",
    &[pos("entries", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let values = require_sequence(
            c,
            &a.value(0),
            "diagonal expects a sequence of entries or blocks",
        )?;
        let values = values
            .iter()
            .map(|value| matrix_or_scalar(c, value))
            .collect::<Result<_>>()?;
        expr(m::diagonal(c.core, values))
    },
)
.staticmethod();

pub static FILLED: Op = Op::method(
    "NativeMatrix.filled",
    "sympy_bela.ext.native.Matrix.filled",
    "NativeMatrix",
    &[pos("value_or_pattern", Ty::Any), pos("shape", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let (rows, cols) = shape_exprs(c, a.value(1))?;
        let input = a.value(0);
        let pattern = if let Some(rows) = sequence_items(c, &input)? {
            rows.iter()
                .map(|row| {
                    require_sequence(c, row, "expected a rectangular sequence of pattern rows")?
                        .iter()
                        .map(|x| c.sympify_expr(x))
                        .collect::<Result<_>>()
                })
                .collect::<Result<_>>()?
        } else {
            vec![vec![c.sympify_expr(&input)?]]
        };
        expr(m::filled_sized(c.core, (&rows, &cols), pattern))
    },
)
.staticmethod();

pub static BANDED: Op = Op::method(
    "NativeMatrix.banded",
    "sympy_bela.ext.native.Matrix.banded",
    "NativeMatrix",
    &[pos("shape", Ty::Any), pos("bands", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let (rows, cols) = shape_exprs(c, a.value(0))?;
        let Some(Items::Mapping(bands)) = c.items(&a.value(1))? else {
            return Err(
                Error::Type("bands must map offsets to scalars or sequences".into()).into(),
            );
        };
        let bands = bands
            .iter()
            .map(|(key, value)| {
                let offset = c.index(key, "band offset")?;
                let band = if let Some(entries) = sequence_items(c, value)? {
                    m::Band::Entries(
                        entries
                            .iter()
                            .map(|e| c.sympify_expr(e))
                            .collect::<Result<_>>()?,
                    )
                } else {
                    m::Band::Constant(c.sympify_expr(value)?)
                };
                Ok((offset, band))
            })
            .collect::<Result<_>>()?;
        expr(m::banded_sized(c.core, (&rows, &cols), bands))
    },
)
.staticmethod();

pub static FROM_FORMULA: Op = Op::method(
    "NativeMatrix.from_formula",
    "sympy_bela.ext.native.Matrix.from_formula",
    "NativeMatrix",
    &[pos("shape", Ty::Any), pos("f", Ty::Callable)],
    Ty::Basic,
    |c, a| {
        let (rows, cols) = shape_exprs(c, a.value(0))?;
        let shape = (&rows, &cols);
        let concrete = m::validate_shape(c.core, shape)?;
        let f = a.value(1);
        bela_native_matrix_support::formula_callback::require_callable(c, &f)?;
        if let Some((m, n)) = concrete
            && (m == 0 || n == 0)
        {
            return expr(m::tabulate(c.core, (m, n), |_, _| {
                unreachable!("empty shape")
            }));
        }
        if let Some(lambda) =
            bela_native_matrix_support::formula_callback::trace(c, &f, &["i", "j"])?
        {
            return expr(m::from_formula(c.core, shape, &lambda));
        }
        let concrete = concrete.ok_or_else(|| {
            Error::Unsupported(
                "a matrix formula with a symbolic shape must be traceable: the indices \
                 support arithmetic, comparisons in if/else and use as function \
                 arguments, but int(i), range(i) or indexing a Python sequence with an \
                 index need a concrete shape"
                    .into(),
            )
        })?;
        expr(m::tabulate(c.core, concrete, |i, j| {
            bela_native_matrix_support::formula_callback::call(c, &f, &[i, j])
        }))
    },
)
.staticmethod();

crate::register_ops! { MATRIX, ENTRY, SHAPE, ROWS, COLUMNS, ROW, COLUMN, TRANSPOSE, CONJUGATE, FROM_BLOCKS, ASSEMBLE, IDENTITY, DIAGONAL, FILLED, BANDED, FROM_FORMULA, MULTIPLY, RMULTIPLY, ADD, SUBTRACT, NEGATE, DET, INVERSE, TRACE, ADJUGATE, IS_INVERTIBLE, JACOBIAN, HESSIAN, POWER, CHARACTERISTIC_POLYNOMIAL, MINIMAL_POLYNOMIAL, EIGENVALUES, IS_DIAGONALIZABLE, DIAGONALIZE, EIGENVECTORS, JORDAN_FORM, LU, QR, CHOLESKY, NORM, RANK, NULL_SPACE, COLUMN_SPACE, ROW_SPACE, ROW_REDUCE, ORTHOGONAL, UPPER, ITER, CASES, GENERIC, WHEN, LU_LOWER, LU_UPPER, LU_PERMUTATION, LU_ITER, LU_CASES, LU_GENERIC, LU_WHEN, ROW_MATRIX, ROW_PIVOTS, ROW_CASES, ROW_GENERIC, ROW_WHEN, SPACE_BASIS, SPACE_DIMENSION, SPACE_CONTAINS, SPACE_CASES, SPACE_GENERIC, SPACE_WHEN, EIGENVALUE, MULTIPLICITY, DIAG_P, DIAG_D, DIAG_ITER, DIAG_CASES, DIAG_GENERIC, DIAG_WHEN, JORDAN_ITER, JORDAN_CASES, JORDAN_GENERIC, JORDAN_WHEN, APPLY_EACH }
