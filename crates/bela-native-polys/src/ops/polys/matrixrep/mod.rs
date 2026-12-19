//! Shared DDM/SDM method shapes. Adapters only snapshot and reconstruct
//! containers; all algebra and result-shape selection lives here.
use super::domainmatrix::{dm_err, items};
use crate::Value;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::elements;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMat, Rep};

pub(crate) fn read(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<Rep>> {
    ctx.host
        .matrix_rep(v)?
        .ok_or_else(|| Error::Type("expected a DDM or SDM".into()).into())
}
pub(crate) fn out(m: Rep) -> Value {
    Value::MatrixRep(Arc::new(m))
}
pub(crate) fn shaped(m: DMat, dense: bool) -> Value {
    out(if dense {
        Rep::Dense(m)
    } else {
        Rep::Sparse(m.to_sparse())
    })
}
fn coefficients(xs: &[Coef], k: &Dom) -> Value {
    Value::List(xs.iter().map(|c| Value::element(k, c.clone())).collect())
}
pub(crate) fn index(i: usize) -> Value {
    Value::int(i as i64)
}
fn indices(xs: Vec<usize>) -> Value {
    Value::List(xs.into_iter().map(index).collect())
}
pub fn rows(m: &Rep) -> Value {
    let d = m.to_dense();
    Value::List(d.a.iter().map(|r| coefficients(r, &d.dom)).collect())
}
fn dod(m: &Rep) -> Value {
    let s = m.to_sparse();
    Value::Dict(
        s.a.iter()
            .map(|(i, r)| {
                (
                    index(*i),
                    Value::Dict(
                        r.iter()
                            .map(|(j, c)| (index(*j), Value::element(&s.dom, c.clone())))
                            .collect(),
                    ),
                )
            })
            .collect(),
    )
}
/// Python str/repr differ for DDM: bare rows vs a typed constructor.
pub fn text(m: &Rep, repr: bool) -> Result<String> {
    let body = if m.is_dense() {
        if repr {
            rows(m).py_repr()?
        } else {
            let d = m.to_dense();
            format!(
                "[{}]",
                d.a.iter()
                    .map(|r| Ok(format!(
                        "[{}]",
                        r.iter()
                            .map(|c| Value::element(&d.dom, c.clone()).py_str())
                            .collect::<Result<Vec<_>>>()?
                            .join(", ")
                    )))
                    .collect::<Result<Vec<_>>>()?
                    .join(", ")
            )
        }
    } else if repr {
        dod(m).py_repr()?
    } else {
        let s = m.to_sparse();
        let rows =
            s.a.iter()
                .map(|(i, row)| {
                    let entries = row
                        .iter()
                        .map(|(j, c)| {
                            Ok(format!(
                                "{j}: {}",
                                Value::element(&s.dom, c.clone()).py_str()?
                            ))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    Ok(format!("{i}: {{{}}}", entries.join(", ")))
                })
                .collect::<Result<Vec<_>>>()?;
        format!("{{{}}}", rows.join(", "))
    };
    if repr {
        let (r, c) = m.shape();
        Ok(format!(
            "{}({body}, ({r}, {c}), {})",
            if m.is_dense() { "DDM" } else { "SDM" },
            m.dom().name()
        ))
    } else {
        Ok(body)
    }
}
pub(crate) fn unary(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    if matches!(name, "to_ddm" | "to_sdm")
        && let Some((_, _, dense)) = ctx.host.matrix_rep_metadata(&a.value(0))?
        && dense == (name == "to_ddm")
    {
        return Ok(a.value(0));
    }
    let m = read(ctx, &a.value(0))?;
    let dense = m.is_dense();
    let d = || m.to_dense();
    let k = m.dom();
    Ok(match name {
        "copy" => out((*m).clone()),
        "to_ddm" => {
            if dense {
                a.value(0)
            } else {
                shaped(d(), true)
            }
        }
        "to_sdm" => {
            if !dense {
                a.value(0)
            } else {
                shaped(d(), false)
            }
        }
        "to_list" => rows(&m),
        "to_list_flat" => {
            let d = d();
            coefficients(&d.a.into_iter().flatten().collect::<Vec<_>>(), k)
        }
        "to_dod" => dod(&m),
        "to_dok" => {
            let s = m.to_sparse();
            Value::Dict(
                s.a.iter()
                    .flat_map(|(i, r)| {
                        r.iter().map(move |(j, c)| {
                            (
                                Value::Tuple(vec![index(*i), index(*j)]),
                                Value::element(k, c.clone()),
                            )
                        })
                    })
                    .collect(),
            )
        }
        "transpose" => match &*m {
            Rep::Dense(x) => out(Rep::Dense(x.transpose())),
            Rep::Sparse(x) => out(Rep::Sparse(x.transpose())),
        },
        "neg" => match &*m {
            Rep::Dense(x) => out(Rep::Dense(x.neg())),
            Rep::Sparse(x) => out(Rep::Sparse(x.neg())),
        },
        "nnz" => index(match &*m {
            Rep::Dense(x) => x.nnz(),
            Rep::Sparse(x) => x.nnz(),
        }),
        "scc" => {
            if !dense && m.shape().0 != m.shape().1 {
                return Err(Error::Assertion("".into()).into());
            }
            Value::List(m.to_sparse().scc().into_iter().map(indices).collect())
        }
        "is_zero_matrix" => Value::Bool(match &*m {
            Rep::Dense(x) => x.is_zero_matrix(),
            Rep::Sparse(x) => x.is_zero_matrix(),
        }),
        "is_upper" => Value::Bool(match &*m {
            Rep::Dense(x) => x.is_upper(),
            Rep::Sparse(x) => x.is_upper(),
        }),
        "is_lower" => Value::Bool(match &*m {
            Rep::Dense(x) => x.is_lower(),
            Rep::Sparse(x) => x.is_lower(),
        }),
        "is_diagonal" => {
            let d = d();
            Value::Bool(
                d.a.iter()
                    .enumerate()
                    .all(|(i, r)| r.iter().enumerate().all(|(j, c)| i == j || c.is_zero())),
            )
        }
        "diagonal" => coefficients(
            &match &*m {
                Rep::Dense(x) => x.diagonal(),
                Rep::Sparse(x) => x.diagonal(),
            },
            k,
        ),
        "det" => Value::element(k, d().det().map_err(dm_err)?),
        "inv" => shaped(d().inv().map_err(dm_err)?, dense),
        "charpoly" => coefficients(
            &match &*m {
                Rep::Dense(x) => x.charpoly().map_err(dm_err)?,
                Rep::Sparse(x) => x.charpoly(),
            },
            k,
        ),
        "rref" | "nullspace" => {
            let (r, p) = match &*m {
                Rep::Dense(x) => {
                    let (r, p) = if name == "rref" {
                        x.rref()
                    } else {
                        x.nullspace()
                    }
                    .map_err(dm_err)?;
                    (Rep::Dense(r), p)
                }
                Rep::Sparse(x) => {
                    let (r, p) = if name == "rref" {
                        x.rref()
                    } else {
                        x.nullspace()
                    }
                    .map_err(dm_err)?;
                    (Rep::Sparse(r), p)
                }
            };
            Value::Tuple(vec![out(r), indices(p)])
        }
        "rref_den" => {
            let (r, den, p) = match &*m {
                Rep::Dense(x) => {
                    let (r, den, p) = x.rref_den().map_err(dm_err)?;
                    (Rep::Dense(r), den, p)
                }
                Rep::Sparse(x) => {
                    let (r, den, p) = x.rref_den().map_err(dm_err)?;
                    (Rep::Sparse(r), den, p)
                }
            };
            Value::Tuple(vec![out(r), Value::element(k, den), indices(p)])
        }
        "particular" => {
            let r = m.to_sparse().particular().map_err(dm_err)?;
            if r.a.values().any(|row| row.keys().any(|j| *j >= r.cols)) {
                return Err(dm_err(bela_polys::matrices::DMError::BadInput(
                    "Column out of range".into(),
                )));
            }
            if dense {
                shaped(r.to_dense(), true)
            } else {
                out(Rep::Sparse(r))
            }
        }
        "lu" => {
            let (l, u, s) = d().lu().map_err(dm_err)?;
            Value::Tuple(vec![
                shaped(l, dense),
                shaped(u, dense),
                Value::List(
                    s.into_iter()
                        .map(|(i, j)| Value::Tuple(vec![index(i), index(j)]))
                        .collect(),
                ),
            ])
        }
        _ => unreachable!("declared unary shape"),
    })
}
pub(crate) fn binary(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let x = read(ctx, &a.value(0))?;
    let dense = x.is_dense();
    if name == "convert_to" {
        let k = ctx
            .domain(&a.value(1))?
            .ok_or_else(|| NativeError::Core(Error::Type("expected a domain".into())))?;
        let result = match &*x {
            Rep::Dense(m) => m.convert_to(&k).map(Rep::Dense),
            Rep::Sparse(m) => m.convert_to(&k).map(Rep::Sparse),
        };
        return match result {
            Ok(r) => Ok(out(r)),
            Err(e) => {
                // Reproduce Domain.convert_from's precise element/type error.
                for row in x.to_dense().a {
                    for c in row {
                        elements::convert_from(ctx, &Value::element(x.dom(), c), &k, x.dom())?;
                    }
                }
                Err(dm_err(e))
            }
        };
    }
    if name == "mul" || name == "rmul" {
        let c = elements::from_value(ctx, &a.value(1), x.dom())?
            .ok_or_else(|| NativeError::Core(Error::Type("expected a domain element".into())))?;
        return Ok(match &*x {
            Rep::Dense(m) => out(Rep::Dense(m.mul_scalar(&c, name == "rmul"))),
            Rep::Sparse(m) => out(Rep::Sparse(m.mul_scalar(&c, name == "rmul"))),
        });
    }
    let y = read(ctx, &a.value(1))?;
    if dense && name == "mul_elementwise" && (x.shape() != y.shape() || x.dom() != y.dom()) {
        return Err(Error::Assertion("".into()).into());
    }
    Ok(match (&*x, &*y) {
        (Rep::Dense(x), Rep::Dense(y)) => out(Rep::Dense(match name {
            "add" => x.add(y).map_err(dm_err)?,
            "sub" => x.sub(y).map_err(dm_err)?,
            "matmul" => x.matmul(y).map_err(dm_err)?,
            "mul_elementwise" => x.mul_elementwise(y),
            _ => unreachable!(),
        })),
        (Rep::Sparse(x), Rep::Sparse(y)) => out(Rep::Sparse(match name {
            "add" => x.add(y),
            "sub" => x.sub(y),
            "matmul" => x.matmul(y).map_err(dm_err)?,
            "mul_elementwise" => x.mul_elementwise(y).map_err(dm_err)?,
            _ => unreachable!(),
        })),
        _ => {
            return Err(Error::Type(format!(
                "expected matching {} representations",
                if dense { "dense" } else { "sparse" }
            ))
            .into());
        }
    })
}
pub(crate) fn from_list(ctx: &Ctx<'_>, a: &Args, dense: bool, flat: bool) -> Result<Value> {
    let shape = items(ctx, &a.value(2))?;
    if shape.len() != 2 {
        return Err(Error::InvalidArgument("expected shape pair".into()).into());
    }
    let dim = |v: &Value| -> Result<usize> {
        ctx.host
            .index_integer(v)?
            .to_i64()
            .and_then(|i| usize::try_from(i).ok())
            .ok_or_else(|| {
                if flat {
                    dm_err(bela_polys::matrices::DMError::BadInput(
                        "Inconsistent flat-list shape".into(),
                    ))
                } else {
                    Error::InvalidArgument("negative shape".into()).into()
                }
            })
    };
    let (r, c) = (dim(&shape[0])?, dim(&shape[1])?);
    let k = ctx
        .domain(&a.value(3))?
        .ok_or_else(|| NativeError::Core(Error::Type("expected a domain".into())))?;
    let data = items(ctx, &a.value(1))?;
    let rows = if flat {
        if data.len() != r.checked_mul(c).ok_or(Error::Memory)? {
            return Err(dm_err(bela_polys::matrices::DMError::BadInput(
                "Inconsistent flat-list shape".into(),
            )));
        }
        (0..r).map(|i| data[i * c..(i + 1) * c].to_vec()).collect()
    } else {
        data.iter()
            .map(|v| items(ctx, v))
            .collect::<Result<Vec<_>>>()?
    };
    if rows.len() != r || rows.iter().any(|row| row.len() != c) {
        return Err(dm_err(bela_polys::matrices::DMError::BadInput(
            "Inconsistent row-list/shape".into(),
        )));
    }
    let rows = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|v| elements::convert(ctx, v, &k))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(shaped(DMat::new(rows, r, c, k), dense))
}
macro_rules! unary_shape {
    ($stat:ident,$class:literal,$module:literal,$name:literal,$arg:literal) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.matrices.", $module, ".", $class, ".", $name),
            $class,
            &[pos($arg, Ty::Any)],
            Ty::Any,
            |ctx, a| unary(ctx, a, $name),
        );
    };
}
macro_rules! binary_shape {
    ($stat:ident,$class:literal,$module:literal,$name:literal,$arg:literal,$rhs:literal) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.matrices.", $module, ".", $class, ".", $name),
            $class,
            &[pos($arg, Ty::Any), pos($rhs, Ty::Any)],
            Ty::Any,
            |ctx, a| binary(ctx, a, $name),
        );
    };
}
macro_rules! list_shape {
    ($stat:ident,$class:literal,$module:literal,$name:literal,$arg:literal,$dense:expr,$flat:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.matrices.", $module, ".", $class, ".", $name),
            $class,
            &[
                pos("cls", Ty::Any),
                pos($arg, Ty::Any),
                pos("shape", Ty::Any),
                pos("domain", Ty::Any),
            ],
            Ty::Any,
            |ctx, a| from_list(ctx, a, $dense, $flat),
        )
        .classmethod();
    };
}
unary_shape!(DDM_COPY, "DDM", "ddm", "copy", "self");
unary_shape!(DDM_TO_DDM, "DDM", "ddm", "to_ddm", "self");
unary_shape!(DDM_TO_SDM, "DDM", "ddm", "to_sdm", "self");
unary_shape!(DDM_TO_LIST, "DDM", "ddm", "to_list", "self");
unary_shape!(DDM_TO_LIST_FLAT, "DDM", "ddm", "to_list_flat", "self");
unary_shape!(DDM_TO_DOD, "DDM", "ddm", "to_dod", "self");
unary_shape!(DDM_TO_DOK, "DDM", "ddm", "to_dok", "self");
unary_shape!(DDM_TRANSPOSE, "DDM", "ddm", "transpose", "self");
unary_shape!(DDM_NEG, "DDM", "ddm", "neg", "a");
unary_shape!(DDM_NNZ, "DDM", "ddm", "nnz", "a");
unary_shape!(DDM_SCC, "DDM", "ddm", "scc", "a");
unary_shape!(DDM_IS_ZERO_MATRIX, "DDM", "ddm", "is_zero_matrix", "self");
unary_shape!(DDM_IS_UPPER, "DDM", "ddm", "is_upper", "self");
unary_shape!(DDM_IS_LOWER, "DDM", "ddm", "is_lower", "self");
unary_shape!(DDM_IS_DIAGONAL, "DDM", "ddm", "is_diagonal", "self");
unary_shape!(DDM_DIAGONAL, "DDM", "ddm", "diagonal", "self");
unary_shape!(DDM_DET, "DDM", "ddm", "det", "a");
unary_shape!(DDM_INV, "DDM", "ddm", "inv", "a");
unary_shape!(DDM_CHARPOLY, "DDM", "ddm", "charpoly", "a");
unary_shape!(DDM_RREF, "DDM", "ddm", "rref", "a");
unary_shape!(DDM_NULLSPACE, "DDM", "ddm", "nullspace", "a");
unary_shape!(DDM_RREF_DEN, "DDM", "ddm", "rref_den", "a");
unary_shape!(DDM_PARTICULAR, "DDM", "ddm", "particular", "a");
unary_shape!(DDM_LU, "DDM", "ddm", "lu", "a");
binary_shape!(DDM_CONVERT_TO, "DDM", "ddm", "convert_to", "self", "K");
binary_shape!(DDM_MUL, "DDM", "ddm", "mul", "a", "b");
binary_shape!(DDM_RMUL, "DDM", "ddm", "rmul", "a", "b");
binary_shape!(DDM_ADD, "DDM", "ddm", "add", "a", "b");
binary_shape!(DDM_SUB, "DDM", "ddm", "sub", "a", "b");
binary_shape!(DDM_MATMUL, "DDM", "ddm", "matmul", "a", "b");
binary_shape!(
    DDM_MUL_ELEMENTWISE,
    "DDM",
    "ddm",
    "mul_elementwise",
    "a",
    "b"
);
pub static DDM_FROM_LIST: Op = Op::method(
    "DDM.from_list",
    "sympy.polys.matrices.ddm.DDM.from_list",
    "DDM",
    &[
        pos("cls", Ty::Any),
        pos("rowslist", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        crate::object::base::construct(
            ctx,
            &a.value(0),
            vec![a.value(1), a.value(2), a.value(3)],
            vec![],
        )
    },
)
.classmethod()
.borrow_objects();
list_shape!(
    DDM_FROM_LIST_FLAT,
    "DDM",
    "ddm",
    "from_list_flat",
    "flat",
    true,
    true
);
unary_shape!(SDM_COPY, "SDM", "sdm", "copy", "A");
unary_shape!(SDM_TO_DDM, "SDM", "sdm", "to_ddm", "M");
unary_shape!(SDM_TO_SDM, "SDM", "sdm", "to_sdm", "M");
unary_shape!(SDM_TO_LIST, "SDM", "sdm", "to_list", "M");
unary_shape!(SDM_TO_LIST_FLAT, "SDM", "sdm", "to_list_flat", "M");
unary_shape!(SDM_TO_DOD, "SDM", "sdm", "to_dod", "M");
unary_shape!(SDM_TO_DOK, "SDM", "sdm", "to_dok", "M");
unary_shape!(SDM_TRANSPOSE, "SDM", "sdm", "transpose", "M");
unary_shape!(SDM_NEG, "SDM", "sdm", "neg", "A");
unary_shape!(SDM_NNZ, "SDM", "sdm", "nnz", "A");
unary_shape!(SDM_SCC, "SDM", "sdm", "scc", "A");
unary_shape!(SDM_IS_ZERO_MATRIX, "SDM", "sdm", "is_zero_matrix", "self");
unary_shape!(SDM_IS_UPPER, "SDM", "sdm", "is_upper", "self");
unary_shape!(SDM_IS_LOWER, "SDM", "sdm", "is_lower", "self");
unary_shape!(SDM_IS_DIAGONAL, "SDM", "sdm", "is_diagonal", "self");
unary_shape!(SDM_DIAGONAL, "SDM", "sdm", "diagonal", "self");
unary_shape!(SDM_DET, "SDM", "sdm", "det", "A");
unary_shape!(SDM_INV, "SDM", "sdm", "inv", "A");
unary_shape!(SDM_CHARPOLY, "SDM", "sdm", "charpoly", "A");
unary_shape!(SDM_RREF, "SDM", "sdm", "rref", "A");
unary_shape!(SDM_NULLSPACE, "SDM", "sdm", "nullspace", "A");
unary_shape!(SDM_RREF_DEN, "SDM", "sdm", "rref_den", "A");
unary_shape!(SDM_PARTICULAR, "SDM", "sdm", "particular", "A");
unary_shape!(SDM_LU, "SDM", "sdm", "lu", "A");
binary_shape!(SDM_CONVERT_TO, "SDM", "sdm", "convert_to", "A", "K");
binary_shape!(SDM_MUL, "SDM", "sdm", "mul", "A", "b");
binary_shape!(SDM_RMUL, "SDM", "sdm", "rmul", "A", "b");
binary_shape!(SDM_ADD, "SDM", "sdm", "add", "A", "B");
binary_shape!(SDM_SUB, "SDM", "sdm", "sub", "A", "B");
binary_shape!(SDM_MATMUL, "SDM", "sdm", "matmul", "A", "B");
binary_shape!(
    SDM_MUL_ELEMENTWISE,
    "SDM",
    "sdm",
    "mul_elementwise",
    "A",
    "B"
);
list_shape!(
    SDM_FROM_LIST,
    "SDM",
    "sdm",
    "from_list",
    "ddm",
    false,
    false
);
list_shape!(
    SDM_FROM_LIST_FLAT,
    "SDM",
    "sdm",
    "from_list_flat",
    "elements",
    false,
    true
);

#[path = "more.rs"]
pub mod more;


/// Sparse lattice reduction without materializing a Python dense intermediate.
fn sparse_lattice(ctx: &Ctx<'_>, a: &Args, transform: bool) -> Result<Value> {
    let matrix = read(ctx, &a.value(0))?;
    let delta = super::dm_algos::delta(ctx, a)?;
    let (basis, change) =
        bela_polys::matrices::lll::lll(&matrix.to_dense(), &delta, transform).map_err(dm_err)?;
    let basis = out(Rep::Sparse(basis.to_sparse()));
    Ok(if let Some(change) = change {
        Value::Tuple(vec![basis, out(Rep::Sparse(change.to_sparse()))])
    } else {
        basis
    })
}
macro_rules! sparse_lattice_shape {
    ($id:ident, $name:literal, $transform:expr) => {
        pub static $id: Op = Op::method(
            concat!("SDM.", $name),
            concat!("sympy.polys.matrices.sdm.SDM.", $name),
            "SDM",
            &[
                pos("A", Ty::Any),
                crate::op::opt("delta", Ty::Any, crate::op::Lit::Name("MPQ(3,4)")),
            ],
            Ty::Any,
            |ctx, a| sparse_lattice(ctx, a, $transform),
        )
        .borrow_objects();
    };
}
sparse_lattice_shape!(SDM_LLL, "lll", false);
sparse_lattice_shape!(SDM_LLL_TRANSFORM, "lll_transform", true);

/// Dense low-level LLL functions and DDM aliases use the same engine shape.
fn dense_lattice(ctx: &Ctx<'_>, a: &Args, transform: bool) -> Result<Value> {
    // SymPy compares delta before inspecting the matrix or converting it.
    if let Some(value) = a.given(1) {
        if matches!(value, Value::None)
            || ctx.host.same_object(value, &Value::None)
            || ctx.string_value(value).is_some()
        {
            return Err(Error::Type(format!(
                "'>=' not supported between instances of 'PythonMPQ' and '{}'",
                ctx.host.type_name(value)
            ))
            .into());
        }
        let delta = ctx.sympify_expr(value)?;
        let quarter = ctx.core.rational(1, 4)?;
        let lower = ctx
            .core
            .relational(bela_core::Compound::LessThan, &delta, &quarter)?;
        let upper =
            ctx.core
                .relational(bela_core::Compound::GreaterThan, &delta, &ctx.core.one())?;
        if ctx.truthy(&Value::Expr(lower))? || ctx.truthy(&Value::Expr(upper))? {
            return Err(dm_err(bela_polys::matrices::DMError::Value(
                "delta must lie in range (0.25, 1)".into(),
            )));
        }
    }
    let matrix = read(ctx, &a.value(0))?;
    let delta = super::dm_algos::delta(ctx, a)?;
    let (basis, change) =
        bela_polys::matrices::lll::lll(&matrix.to_dense(), &delta, transform).map_err(dm_err)?;
    let basis = out(Rep::Dense(basis));
    Ok(if let Some(change) = change {
        Value::Tuple(vec![basis, out(Rep::Dense(change))])
    } else {
        basis
    })
}
macro_rules! dense_lattice_function {
    ($id:ident,$name:literal,$transform:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.polys.matrices.lll.", $name),
            &[
                pos("x", Ty::Any),
                crate::op::opt("delta", Ty::Any, crate::op::Lit::Name("MPQ(3,4)")),
            ],
            Ty::Any,
            |ctx, a| dense_lattice(ctx, a, $transform),
        )
        .borrow_objects();
    };
}
dense_lattice_function!(DDM_LLL_FUNCTION, "ddm_lll", false);
dense_lattice_function!(DDM_LLL_TRANSFORM_FUNCTION, "ddm_lll_transform", true);
pub static DDM_LLL: Op = Op::alias(
    &DDM_LLL_FUNCTION,
    "DDM.lll",
    "sympy.polys.matrices.ddm.DDM.lll",
    "DDM",
);
pub static DDM_LLL_TRANSFORM: Op = Op::alias(
    &DDM_LLL_TRANSFORM_FUNCTION,
    "DDM.lll_transform",
    "sympy.polys.matrices.ddm.DDM.lll_transform",
    "DDM",
);
