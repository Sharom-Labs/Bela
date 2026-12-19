//! Signature-shared matrix-expression rules and structural views.
use crate::error::Result;
use crate::op::{Lit, Param, Ty, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Value};
use matrix_owner::MatrixClass;
use std::sync::Arc;
use bela_core::{Error, Expr};
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::{self as mx};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

const SELF: Param = pos("self", Ty::Basic);
macro_rules! unary_functions {
    ($($s:ident, $name:literal, $module:literal, $arg:literal, $k:expr;)*) => {
        $(pub static $s: Op=Op::function($name,concat!("sympy.matrices.expressions.",$module,".",$name),&[pos($arg,Ty::Basic)],Ty::Any,$k);)*
    };
}
unary_functions! {
    BC_MATADD, "bc_matadd", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_matadd");
    BC_IDENT, "bc_block_plus_ident", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_block_plus_ident");
    BC_DIST, "bc_dist", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_dist");
    BC_MATMUL, "bc_matmul", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_matmul");
    BC_TRANSPOSE, "bc_transpose", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_transpose");
    BC_INVERSE, "bc_inverse", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_inverse");
    BC_UNPACK, "bc_unpack", "blockmatrix", "expr", |c,a| block_rule(c,a,"bc_unpack");
    DEBLOCK, "deblock", "blockmatrix", "B", |c,a| block_rule(c,a,"deblock");
    REBLOCK, "reblock_2x2", "blockmatrix", "expr", |c,a| block_rule(c,a,"reblock_2x2");
    BLOCKINVERSE1, "blockinverse_1x1", "blockmatrix", "expr", |c,a| block_rule(c,a,"blockinverse_1x1");
    BLOCKINVERSE2, "blockinverse_2x2", "blockmatrix", "expr", |c,a| block_rule(c,a,"blockinverse_2x2");
    DISTRIBUTE, "distribute_monom", "matmul", "mul", |c,a| mul_rule(c,a,"distribute_monom");
    ANY_ZEROS, "any_zeros", "matmul", "mul", |c,a| mul_rule(c,a,"any_zeros");
    REMOVE_IDS, "remove_ids", "matmul", "mul", |c,a| mul_rule(c,a,"remove_ids");
    FACTOR_IN_FRONT, "factor_in_front", "matmul", "mul", |c,a| mul_rule(c,a,"factor_in_front");
    COMBINE_ONES, "combine_one_matrices", "matmul", "mul", |c,a| mul_rule(c,a,"combine_one_matrices");
    COMBINE_POWERS, "combine_powers", "matmul", "mul", |c,a| mul_rule(c,a,"combine_powers");
    COMBINE_PERMUTATIONS, "combine_permutations", "matmul", "mul", |c,a| mul_rule(c,a,"combine_permutations");
    COMBINE_KRONECKER, "combine_kronecker", "kronecker", "expr", |c,a| Ok(Value::Expr(mx::kronecker::combine_kronecker(&a.expr(c,0)?)?));
    DIAGONALIZE, "diagonalize_vector", "diagonal", "vector", |c,a| Ok(Value::Expr(mx::doit::doit(&mx::diagonal::diag_matrix(c.core,&expression(c,&a.value(0))?)?,true)?));
    LU, "lu", "factorizations", "expr", |c,a| factors(c,a,&[MatClass::LofLU,MatClass::UofLU]);
    QR, "qr", "factorizations", "expr", |c,a| factors(c,a,&[MatClass::QofQR,MatClass::RofQR]);
    EIG, "eig", "factorizations", "expr", |c,a| factors(c,a,&[MatClass::EigenValues,MatClass::EigenVectors]);
    SVD, "svd", "factorizations", "expr", |c,a| factors(c,a,&[MatClass::UofSVD,MatClass::SofSVD,MatClass::VofSVD]);
    PER, "per", "determinant", "matexpr", |c,a| Ok(Value::Expr(mx::doit::doit(&mx::determinant::permanent(c.core,&expression(c,&a.value(0))?)?,true)?));
}
macro_rules! unary_methods {
    ($($s:ident, $class:literal, $module:literal, $name:literal, $k:expr;)*) => {
        $(pub static $s: Op=Op::method(concat!($class,".",$name),concat!("sympy.matrices.expressions.",$module,".",$class,".",$name),$class,&[SELF],Ty::Any,$k);)*
    };
}
unary_methods! {
    BLOCK_TRANSPOSE, "BlockMatrix", "blockmatrix", "transpose", |c,a| Ok(Value::Expr(mx::doit::transpose(&a.expr(c,0)?)?));
    LDU, "BlockMatrix", "blockmatrix", "LDUdecomposition", |c,a| decomposition(c,a,"LDU");
    UDL, "BlockMatrix", "blockmatrix", "UDLdecomposition", |c,a| decomposition(c,a,"UDL");
    BLOCK_LU, "BlockMatrix", "blockmatrix", "LUdecomposition", |c,a| decomposition(c,a,"LU");
    COEFF_MATMUL, "MatMul", "matmul", "as_coeff_matrices", coeff_matrices;
    MATMUL_COEFF_MMUL, "MatMul", "matmul", "as_coeff_mmul", coeff_mmul;
    COEFF_MMUL, "MatrixExpr", "matexpr", "as_coeff_mmul", coeff_mmul;
    AS_MUTABLE, "MatrixExpr", "matexpr", "as_mutable", as_mutable;
    MATADD_MINUS, "MatAdd", "matadd", "could_extract_minus_sign", |c,a| Ok(Value::Bool(c.core.has_minus_sign(&a.expr(c,0)?)?));
}
pub static MERGE_EXPLICIT: Op = Op::function(
    "matmul.merge_explicit",
    "sympy.matrices.expressions.matmul.merge_explicit",
    &[pos("matmul", Ty::Basic)],
    Ty::Any,
    |c, a| mul_rule(c, a, "merge_explicit"),
);
pub static SCHUR: Op = Op::method(
    "BlockMatrix.schur",
    "sympy.matrices.expressions.blockmatrix.BlockMatrix.schur",
    "BlockMatrix",
    &[
        SELF,
        opt("mat", Ty::Any, Lit::Str("A")),
        opt("generalized", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        let which = c.string(&a.value(1), "mat")?;
        let generalized = a.truthy(c, 2)?;
        global(c, || mx::blockcollapse::schur(&e, &which, generalized)).map(Value::Expr)
    },
);
pub static STRUCTURAL: Op = Op::method(
    "BlockMatrix.structurally_equal",
    "sympy.matrices.expressions.blockmatrix.BlockMatrix.structurally_equal",
    "BlockMatrix",
    &[SELF, pos("other", Ty::Any)],
    Ty::Any,
    structural,
);
pub static VALID_INDEX: Op = Op::method(
    "MatrixExpr.valid_index",
    "sympy.matrices.expressions.matexpr.MatrixExpr.valid_index",
    "MatrixExpr",
    &[SELF, pos("i", Ty::Any), pos("j", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(
            mx::matexpr::valid_index(&a.expr(c, 0)?, &a.expr(c, 1)?, &a.expr(c, 2)?)?
                != Some(false),
        ))
    },
);
pub static REAL_IMAG: Op = Op::method(
    "MatrixExpr.as_real_imag",
    "sympy.matrices.expressions.matexpr.MatrixExpr.as_real_imag",
    "MatrixExpr",
    &[SELF, opt("deep", Ty::Any, Lit::Bool(true)), varkw("hints")],
    Ty::Any,
    real_imag,
);
pub static ARGS_CNC: Op = Op::method(
    "MatMul.args_cnc",
    "sympy.matrices.expressions.matmul.MatMul.args_cnc",
    "MatMul",
    &[
        SELF,
        opt("cset", Ty::Any, Lit::Bool(false)),
        opt("warn", Ty::Any, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    args_cnc,
);
pub static ONLY_SQUARES: Op = Op::function(
    "only_squares",
    "sympy.matrices.expressions.matmul.only_squares",
    &[varargs("matrices", Ty::Basic)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            mx::matmul::only_squares(&a.varargs_exprs(c)?)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
);
pub static BOUNDS: Op = Op::function(
    "bounds",
    "sympy.matrices.expressions.blockmatrix.bounds",
    &[pos("sizes", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            bounds(c, &a.value(0))?
                .into_iter()
                .map(|(x, y)| Value::Tuple(vec![x, y]))
                .collect(),
        ))
    },
);
pub static BLOCKCUT: Op = Op::function(
    "blockcut",
    "sympy.matrices.expressions.blockmatrix.blockcut",
    &[
        pos("expr", Ty::Basic),
        pos("rowsizes", Ty::Any),
        pos("colsizes", Ty::Any),
    ],
    Ty::Any,
    blockcut,
);
fn expression(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if super::is_matrix_base(c, v) {
        return Ok(bela_core::matrix_node::from_matrix(
            c.core,
            &c.host.matrix(v)?,
        ));
    }
    c.convert(v)
}
fn tuple(xs: Vec<Expr>) -> Value {
    Value::Tuple(xs.into_iter().map(Value::Expr).collect())
}
fn global<T>(c: &Ctx<'_>, f: impl FnOnce() -> bela_core::Result<T>) -> Result<T> {
    Ok(mx::blockcollapse::with_global(
        &c.host.global_assumptions()?,
        f,
    )?)
}
fn block_rule(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let e = a.expr(c, 0)?;
    global(c, || mx::blockcollapse::rule_by_name(name, &e)).map(Value::Expr)
}
fn mul_rule(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    Ok(Value::Expr(
        mx::matmul::rule(name, &a.expr(c, 0)?).expect("declared rule")?,
    ))
}
fn factors(c: &Ctx<'_>, a: &Args, classes: &[MatClass]) -> Result<Value> {
    let e = a.expr(c, 0)?;
    Ok(tuple(
        classes
            .iter()
            .map(|cls| mx::raw(c.core, *cls, vec![e.clone()]))
            .collect(),
    ))
}
fn decomposition(c: &Ctx<'_>, a: &Args, kind: &str) -> Result<Value> {
    Ok(tuple(mx::blockcollapse::decomposition(
        &a.expr(c, 0)?,
        kind,
    )?))
}
fn coeff_mmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = mx::matadd::as_coeff_mmul(&a.expr(c, 0)?)?;
    Ok(tuple(vec![x, y]))
}
fn coeff_matrices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, ys) = mx::matmul::as_coeff_matrices(&a.expr(c, 0)?)?;
    Ok(Value::Tuple(vec![
        Value::Expr(x),
        Value::List(ys.into_iter().map(Value::Expr).collect()),
    ]))
}
fn as_mutable(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = mx::matexpr::as_explicit(&a.expr(c, 0)?)?;
    Ok(matrix_owner::values::from_arc(Arc::new((
        bela_core::matrix_node::to_matrix(&e)?,
        MatrixClass::MutableDense,
    ))))
}
fn structural(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = a.expr(c, 0)?;
    let Ok(y) = a.expr(c, 1) else {
        return Ok(Value::Bool(false));
    };
    if !matches!(
        mx::class(&y),
        Some(MatClass::BlockMatrix | MatClass::BlockDiagMatrix)
    ) {
        return Ok(Value::Bool(false));
    }
    let xb = mx::blockmatrix::blocks(&x)?;
    let yb = mx::blockmatrix::blocks(&y)?;
    Ok(Value::Bool(
        mx::shape(&x)? == mx::shape(&y)?
            && (xb.rows, xb.cols) == (yb.rows, yb.cols)
            && mx::blockmatrix::block_sizes(&x)? == mx::blockmatrix::block_sizes(&y)?,
    ))
}
fn real_imag(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let conj = mx::doit::eval_conjugate(&e)?;
    let sum = mx::ops::binary(mx::ops::Op::Add, &e, &conj)?
        .ok_or_else(|| Error::Type("expected matrix".into()))?;
    let diff = mx::ops::binary(mx::ops::Op::Sub, &e, &conj)?
        .ok_or_else(|| Error::Type("expected matrix".into()))?;
    Ok(tuple(vec![
        mx::ops::mul(&c.core.rational(1, 2)?, &sum)?,
        mx::ops::mul(
            &c.core.mul([
                c.core.rational(-1, 2)?,
                c.core.special(bela_core::Special::ImaginaryUnit),
            ])?,
            &diff,
        )?,
    ]))
}
fn args_cnc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let mut comm = vec![];
    let mut noncomm = vec![];
    for x in e.args() {
        if bela_core::assume::ask(x, bela_core::assume::Fact::Commutative) == Some(true) {
            comm.push(x.clone());
        } else {
            noncomm.push(x.clone());
        }
    }
    let cset = a.truthy(c, 1)?;
    if cset && a.truthy(c, 2)? {
        let mut seen = vec![];
        let repeated: Vec<_> = comm
            .iter()
            .filter(|x| {
                if seen.contains(x) {
                    return false;
                }
                seen.push(*x);
                comm.iter().filter(|y| *x == *y).count() > 1
            })
            .cloned()
            .map(Value::Expr)
            .collect();
        if !repeated.is_empty() {
            return Err(Error::InvalidArgument(format!(
                "repeated commutative arguments: {}",
                c.host.to_str(&Value::List(repeated))?
            ))
            .into());
        }
    }
    if cset {
        let mut unique = vec![];
        comm.retain(|x| {
            if unique.contains(x) {
                false
            } else {
                unique.push(x.clone());
                true
            }
        });
    }
    let comm = comm.into_iter().map(Value::Expr).collect();
    Ok(Value::List(vec![
        if cset {
            Value::Set(comm)
        } else {
            Value::List(comm)
        },
        Value::List(noncomm.into_iter().map(Value::Expr).collect()),
    ]))
}
fn bounds(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    let mut low = Value::int(0);
    let mut out = vec![];
    let values = match c
        .items(v)?
        .ok_or_else(|| Error::Type("sizes must be iterable".into()))?
    {
        crate::Items::Mapping(kv) => kv.into_iter().map(|(k, _)| k).collect(),
        crate::Items::Sequence(xs) | crate::Items::Set(xs) => xs,
    };
    for v in values {
        let integer = |v: &Value| match v {
            Value::Int(i) => Some(i.clone()),
            Value::Bool(b) => Some(bela_core::Integer::from(i64::from(*b))),
            _ => None,
        };
        let high = if let (Some(x), Some(y)) = (integer(&low), integer(&v)) {
            Value::Int(x.add(&y))
        } else if matches!(low, Value::Float(_))
            && matches!(v, Value::Int(_) | Value::Bool(_) | Value::Float(_))
            || matches!(v, Value::Float(_)) && matches!(low, Value::Int(_) | Value::Bool(_))
        {
            let x = crate::context::native_float(&low).expect("builtin number");
            let y = crate::context::native_float(&v).expect("builtin number");
            if matches!(low, Value::Int(_)) && !x.is_finite()
                || matches!(v, Value::Int(_)) && !y.is_finite()
            {
                return Err(Error::Overflow("int too large to convert to float".into()).into());
            }
            Value::Float(x + y)
        } else {
            if c.string_value(&v).is_some()
                || matches!(
                    v,
                    Value::None
                        | Value::Str(_)
                        | Value::List(_)
                        | Value::Tuple(_)
                        | Value::Dict(_)
                        | Value::Set(_)
                        | Value::FrozenSet(_)
                )
            {
                return Err(Error::Type(format!(
                    "unsupported operand type(s) for +: '{}' and '{}'",
                    c.host.type_name(&low),
                    c.host.type_name(&v)
                ))
                .into());
            }
            Value::Expr(c.core.add([c.convert(&low)?, c.convert(&v)?])?)
        };
        out.push((low, high.clone()));
        low = high;
    }
    Ok(out)
}
fn blockcut(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let rows = bounds(c, &a.value(1))?;
    let cols = bounds(c, &a.value(2))?;
    let mut out = vec![];
    for (lo, hi) in rows {
        let mut row = vec![];
        for (cl, ch) in &cols {
            row.push(mx::slice::new(
                c.core,
                &e,
                &mx::slice::Index::Slice(Some(c.convert(&lo)?), Some(c.convert(&hi)?), None),
                &mx::slice::Index::Slice(Some(c.convert(cl)?), Some(c.convert(ch)?), None),
            )?);
        }
        out.push(row);
    }
    Ok(Value::Expr(mx::blockmatrix::new(c.core, out)?))
}
