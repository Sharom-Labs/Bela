//! `sympy.matrices` by name: the explicit matrix constructors and
//! functions (`eye`, `zeros`, `ones`, `diag`, `jordan_cell`, `hessian`,
//! `wronskian`, `casoratian`, `GramSchmidt`, the rotation matrices, ...)
//! and the matrix expression classes (`MatrixSymbol`, `Identity`,
//! `MatAdd`, `MatMul`, `Inverse`, `Transpose`, `BlockMatrix`, ...) with
//! their module functions (`trace`, `per`, `hadamard_product`,
//! `kronecker_product`, `block_collapse`, `diagonalize_vector`).
//!
//! Explicit matrices are `ImmutableDenseMatrix` expressions (a Python list
//! of rows is a `Tuple` of row `Tuple`s, as `Matrix` takes).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::CalculusContext as _;
use bela_matrix::prelude::JordanContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::matrix_data::DetMethod;
use crate::matrix_data::Matrix;
use crate::more::{matrix, to_matrix};
use crate::{Kwargs, arity, integer_value, is_tuple, items};
use bela_core::matrix_node as immutable;
use bela_matrices::expressions::MatClass;

use bela_matrices::expressions::blockmatrix;
use bela_matrices::expressions::{self as mx};

/// The names of this module, sorted.
pub(crate) const NAMES: &[&str] = &[
    "Adjoint",
    "BlockDiagMatrix",
    "BlockMatrix",
    "Determinant",
    "DiagMatrix",
    "DiagonalMatrix",
    "DiagonalOf",
    "DotProduct",
    "FunctionMatrix",
    "GramSchmidt",
    "HadamardPower",
    "HadamardProduct",
    "Identity",
    "ImmutableDenseMatrix",
    "ImmutableMatrix",
    "Inverse",
    "KroneckerProduct",
    "MatAdd",
    "MatMul",
    "MatPow",
    "MatrixSymbol",
    "MutableDenseMatrix",
    "OneMatrix",
    "Permanent",
    "Trace",
    "Transpose",
    "ZeroMatrix",
    "casoratian",
    "diag",
    "diagonalize_vector",
    "eye",
    "hessian",
    "jordan_cell",
    "matrix_multiply_elementwise",
    "ones",
    "per",
    "rot_axis1",
    "rot_axis2",
    "rot_axis3",
    "rot_ccw_axis1",
    "rot_ccw_axis2",
    "rot_ccw_axis3",
    "rot_givens",
    "wronskian",
    "zeros",
];

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Expr>> {
    let one = || -> Result<Expr> {
        arity(name, args, 1, 1)?;
        Ok(args[0].clone())
    };
    let explicit = |m: &Matrix| immutable::from_matrix(c, m);
    Ok(Some(match name {
        "ImmutableDenseMatrix" | "ImmutableMatrix" | "MutableDenseMatrix" => matrix(c, args)?,
        "eye" | "zeros" | "ones" => fill(c, name, args)?,
        "diag" => diag(c, args, kw)?,
        "jordan_cell" => {
            arity(name, args, 2, 2)?;
            let n = dim(&args[1])?;
            explicit(&c.jordan_block(n, &args[0]))
        }
        "matrix_multiply_elementwise" => {
            arity(name, args, 2, 2)?;
            let (a, b) = (to_matrix(&args[0])?, to_matrix(&args[1])?);
            if (a.rows, a.cols) != (b.rows, b.cols) {
                return Err(Error::Shape(format!(
                    "Matrix shapes must agree ({}, {}) != ({}, {})",
                    a.rows, a.cols, b.rows, b.cols
                )));
            }
            let data = a
                .data
                .iter()
                .zip(&b.data)
                .map(|(x, y)| c.mul([x.clone(), y.clone()]))
                .collect::<Result<Vec<_>>>()?;
            explicit(&Matrix::new(a.rows, a.cols, data))
        }
        "GramSchmidt" => {
            arity(name, args, 1, 2)?;
            let orthonormal = match args.get(1) {
                Some(e) => truthy(e),
                None => kw.bool("orthonormal", false)?,
            };
            let vecs = items(&args[0])
                .iter()
                .map(to_matrix)
                .collect::<Result<Vec<_>>>()?;
            let out = c.matrix_orthogonalize(&vecs, orthonormal, true)?;
            c.tuple(&out.iter().map(explicit).collect::<Vec<_>>())?
        }
        "hessian" => {
            arity(name, args, 2, 3)?;
            let vars = vector_items(&args[1])?;
            if vars.is_empty() {
                return Err(Error::Shape("`len(varlist)` must not be zero.".into()));
            }
            let cs = args.get(2).map(items).unwrap_or_default();
            explicit(&c.matrix_hessian(&args[0], &vars, &cs)?)
        }
        "wronskian" => {
            arity(name, args, 2, 3)?;
            let method = match args.get(2) {
                Some(m) => crate::display::to_str(m),
                None => kw.string("method", "bareiss")?,
            };
            let m = DetMethod::from_name(&method).ok_or_else(|| {
                Error::InvalidArgument(format!("Determinant method '{method}' unrecognized"))
            })?;
            c.matrix_wronskian(&items(&args[0]), &args[1], m)?
        }
        "casoratian" => {
            arity(name, args, 2, 3)?;
            let zero = match args.get(2) {
                Some(e) => truthy(e),
                None => kw.bool("zero", true)?,
            };
            c.matrix_casoratian(&items(&args[0]), &args[1], zero)?
        }
        "rot_givens" => {
            arity(name, args, 3, 4)?;
            let d = match args.get(3) {
                Some(d) => d.clone(),
                None => kw.opt_expr("dim").unwrap_or_else(|| c.integer(3)),
            };
            rot_givens(c, &args[0], &args[1], &args[2], &d)?
        }
        "rot_axis1" | "rot_axis2" | "rot_axis3" | "rot_ccw_axis1" | "rot_ccw_axis2"
        | "rot_ccw_axis3" => {
            let (i, j) = match name {
                "rot_axis3" => (0, 1),
                "rot_axis2" => (2, 0),
                "rot_axis1" => (1, 2),
                "rot_ccw_axis3" => (1, 0),
                "rot_ccw_axis2" => (0, 2),
                _ => (2, 1),
            };
            explicit(&c.matrix_rot_givens(i, j, &one()?, 3)?)
        }
        "per" => {
            let p = mx::new::construct(c, MatClass::Permanent, vec![one()?], Default::default())?;
            c.doit(&p)?
        }
        "diagonalize_vector" => {
            let d = mx::new::construct(c, MatClass::DiagMatrix, vec![one()?], Default::default())?;
            mx::doit::doit(&d, true)?
        }
        "BlockMatrix" => {
            arity(name, args, 1, 1)?;
            let rows = items(&args[0]).iter().map(items).collect::<Vec<_>>();
            blockmatrix::new(c, rows)?
        }
        "MatrixSymbol" => {
            arity(name, args, 3, 3)?;
            let label = match args[0].node() {
                Node::Symbol(_) => c.str_atom(&crate::display::to_str(&args[0])),
                _ => args[0].clone(),
            };
            class_new(
                c,
                MatClass::MatrixSymbol,
                vec![label, args[1].clone(), args[2].clone()],
                kw,
            )?
        }
        _ => match MatClass::from_name(name) {
            Some(k) if NAMES.contains(&name) => class_new(c, k, args.to_vec(), kw)?,
            _ => return Ok(None),
        },
    }))
}

/// `cls(*args, evaluate=False, check=True)` of a matrix expression class.
fn class_new(c: &Context, k: MatClass, args: Vec<Expr>, kw: &mut Kwargs<'_>) -> Result<Expr> {
    let mut o = mx::new::Options::default();
    o.evaluate = kw.bool("evaluate", o.evaluate)?;
    o.check = kw.bool("check", o.check)?;
    mx::new::construct(c, k, args, o)
}

/// Python's truth of a keyword given positionally.
fn truthy(e: &Expr) -> bool {
    !(e.is_zero() || matches!(e.node(), Node::Special(crate::Special::False)))
}

/// A non-negative integer dimension.
fn dim(e: &Expr) -> Result<usize> {
    integer_value(e)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| Error::InvalidArgument(format!("bad matrix dimension {e}")))
}

/// The variables of `hessian`: a `Tuple`, or a row or column vector.
fn vector_items(e: &Expr) -> Result<Vec<Expr>> {
    if is_tuple(e) {
        return Ok(items(e));
    }
    if mx::class(e).is_some() {
        let m = to_matrix(e)?;
        if m.rows != 1 && m.cols != 1 {
            return Err(Error::Shape(
                "`varlist` must be a column or row vector.".into(),
            ));
        }
        return Ok(m.data);
    }
    Err(Error::InvalidArgument(
        "Improper variable list in hessian function".into(),
    ))
}

/// `eye(rows, cols=None)`, `zeros(...)`, `ones(...)`.
fn fill(c: &Context, name: &str, args: &[Expr]) -> Result<Expr> {
    arity(name, args, 1, 2)?;
    let int = |e: &Expr| {
        integer_value(e).ok_or_else(|| Error::InvalidArgument(format!("{e} is not an integer")))
    };
    let r = int(&args[0])?;
    let k = match args.get(1) {
        Some(e) => int(e)?,
        None => r,
    };
    if r < 0 || k < 0 {
        return Err(Error::InvalidArgument(format!(
            "Cannot create a {r} x {k} matrix. Both dimensions must be positive"
        )));
    }
    let (r, k) = (r as usize, k as usize);
    let data = (0..r * k)
        .map(|i| match name {
            "ones" => c.one(),
            "eye" if i / k == i % k => c.one(),
            _ => c.zero(),
        })
        .collect();
    immutable::new(c, r, k, data)
}

/// `diag(*values)`: scalars, explicit matrices and lists (`Tuple`s, read
/// as `Matrix` reads them) placed corner to corner.
fn diag(c: &Context, args: &[Expr], kw: &mut Kwargs<'_>) -> Result<Expr> {
    if !kw.bool("strict", true)? || kw.bool("unpack", false)? {
        return Err(Error::Unsupported(
            "diag with strict=False or unpack=True".into(),
        ));
    }
    let mut blocks: Vec<Matrix> = vec![];
    for a in args {
        if is_tuple(a) {
            blocks.push(to_matrix(&matrix(c, std::slice::from_ref(a))?)?);
        } else if mx::class(a).is_some() {
            blocks.push(to_matrix(a)?);
        } else {
            blocks.push(Matrix::new(1, 1, vec![a.clone()]));
        }
    }
    let rows = blocks.iter().map(|b| b.rows).sum::<usize>();
    let cols = blocks.iter().map(|b| b.cols).sum::<usize>();
    let mut out = Matrix::zeros(c, rows, cols);
    let (mut r0, mut c0) = (0, 0);
    for b in &blocks {
        for i in 0..b.rows {
            for j in 0..b.cols {
                out.data[(r0 + i) * cols + c0 + j] = b.get(i, j).clone();
            }
        }
        r0 += b.rows;
        c0 += b.cols;
    }
    Ok(immutable::from_matrix(c, &out))
}

/// `rot_givens(i, j, theta, dim=3)` with SymPy's argument checks.
fn rot_givens(c: &Context, i: &Expr, j: &Expr, theta: &Expr, d: &Expr) -> Result<Expr> {
    let dv = integer_value(d).filter(|v| *v >= 2).ok_or_else(|| {
        Error::InvalidArgument(format!("dim must be an integer biggen than one, got {d}."))
    })?;
    if i == j {
        return Err(Error::InvalidArgument(format!(
            "i and j must be different, got ({i}, {j})"
        )));
    }
    let idx = |e: &Expr| integer_value(e).filter(|v| (0..dv).contains(v));
    let (Some(iv), Some(jv)) = (idx(i), idx(j)) else {
        return Err(Error::InvalidArgument(format!(
            "i and j must be integers between 0 and {}, got i={i} and j={j}.",
            dv - 1
        )));
    };
    let m = c.matrix_rot_givens(iv as usize, jv as usize, theta, dv as usize)?;
    Ok(immutable::from_matrix(c, &m))
}
