//! Constructors and multi-result/variadic shapes over the same representations.
use super::super::domainmatrix as dm;
use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::bind;
use crate::op::{Lit, opt, varargs};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn invoke(ctx: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    op.run(ctx, &bind(op, args, Vec::<(String, Value)>::new())?)
}
fn unwrapped(v: Value, dense: bool) -> Result<Value> {
    let __n16_source_10 = v;
    let Some(m) = crate::models::transport::domain_matrix(&__n16_source_10) else {
        unreachable!("matrix constructor")
    };
    Ok(if dense {
        out(Rep::Dense(m.to_dense()))
    } else {
        out(Rep::Sparse(m.to_sparse()))
    })
}
fn dm_value(m: &Arc<Rep>) -> Value {
    Value::DomainMatrix(m.clone())
}
fn dim(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    ctx.index(v, "dimension").and_then(|i| {
        usize::try_from(i).map_err(|_| Error::InvalidArgument("negative dimension".into()).into())
    })
}
fn shape(ctx: &Ctx<'_>, v: &Value) -> Result<(usize, usize)> {
    if let Value::Int(_) = v {
        let n = dim(ctx, v)?;
        return Ok((n, n));
    }
    let xs = items(ctx, v)?;
    let [r, c] = xs.as_slice() else {
        return Err(Error::InvalidArgument("expected shape pair".into()).into());
    };
    Ok((dim(ctx, r)?, dim(ctx, c)?))
}
fn constructor(ctx: &Ctx<'_>, a: &Args, name: &str, dense: bool) -> Result<Value> {
    if name == "from_ddm" {
        return Ok(shaped(read(ctx, &a.value(1))?.to_dense(), dense));
    }
    if name == "diag" {
        return unwrapped(
            invoke(
                ctx,
                &dm::construct::DIAG,
                vec![
                    Value::None,
                    a.value(1),
                    a.value(2),
                    if dense { Value::None } else { a.value(3) },
                ],
            )?,
            dense,
        );
    }
    if matches!(name, "zeros" | "ones" | "eye") {
        let (r, c) = shape(ctx, &a.value(1)).map_err(|error| match &error {
            NativeError::Core(Error::InvalidArgument(message))
                if dense && message == "negative dimension" =>
            {
                dm_err(bela_polys::matrices::DMError::BadInput(
                    "Inconsistent row-list/shape".into(),
                ))
            }
            _ => error,
        })?;
        let k = ctx
            .domain(&a.value(2))?
            .ok_or_else(|| NativeError::Core(Error::Type("expected a domain".into())))?;
        if !dense && matches!(name, "zeros" | "eye") {
            return Ok(out(Rep::Sparse(if name == "eye" {
                bela_polys::matrices::SMat::eye(r, c, &k)
            } else {
                bela_polys::matrices::SMat::zeros(r, c, &k)
            })));
        }
        let mut m = if name == "eye" {
            DMat::eye(r, c, &k)
        } else {
            DMat::zeros(r, c, &k)
        };
        if name == "ones" {
            for row in &mut m.a {
                row.fill(k.one());
            }
        }
        return Ok(shaped(m, dense));
    }
    if dense && matches!(name, "from_dod" | "from_dok") {
        let matrix = dm::construct::dense_from_mapping(ctx, a, name == "from_dod")?;
        return Ok(out(Rep::Dense(matrix)));
    }
    let op = match name {
        "from_dod" => &dm::construct::FROM_DOD,
        "from_dok" => &dm::construct::FROM_DOK,
        "from_flat_nz" => &dm::construct::FROM_FLAT_NZ,
        _ => unreachable!(),
    };
    let first = if name == "from_flat_nz" {
        Value::DomainMatrix(Arc::new(Rep::Dense(DMat::zeros(0, 0, &Dom::ZZ))))
    } else {
        Value::None
    };
    unwrapped(
        invoke(ctx, op, vec![first, a.value(1), a.value(2), a.value(3)])?,
        dense,
    )
}
fn unary_more(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    if name == "to_dfm_or_ddm" && ctx.host.flint_ground_types() {
        let m = read(ctx, &a.value(0))?.to_dense();
        if crate::ops::polys_dfm::supports(ctx, &m.dom) {
            return crate::ops::polys_dfm::new(ctx, &m);
        }
    }
    if name == "to_dfm_or_ddm"
        && matches!(
            ctx.host.matrix_rep_metadata(&a.value(0))?,
            Some((_, _, true))
        )
    {
        return Ok(a.value(0));
    }
    let m = read(ctx, &a.value(0))?;
    let dense = m.is_dense();
    match name {
        "to_dfm_or_ddm" => Ok(if dense {
            a.value(0)
        } else {
            shaped(m.to_dense(), true)
        }),
        "to_flat_nz" => invoke(ctx, &dm::construct::TO_FLAT_NZ, vec![dm_value(&m)]),
        "fflu" => {
            let (p, l, d, u) = m.to_dense().fflu().map_err(dm_err)?;
            Ok(Value::Tuple(vec![
                shaped(p, dense),
                shaped(l, dense),
                shaped(d, dense),
                shaped(u, dense),
            ]))
        }
        "qr" => {
            let (q, r) = m.to_dense().qr().map_err(dm_err)?;
            Ok(Value::Tuple(vec![shaped(q, dense), shaped(r, dense)]))
        }
        _ => unreachable!(),
    }
}
fn binary_more(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let m = read(ctx, &a.value(0))?;
    let dense = m.is_dense();
    if name == "lu_solve" {
        let rhs = read(ctx, &a.value(1))?;
        return Ok(shaped(
            m.to_dense().lu_solve(&rhs.to_dense()).map_err(dm_err)?,
            dense,
        ));
    }
    let pivots = if a.value(1).is_none() {
        None
    } else {
        Some(
            items(ctx, &a.value(1))?
                .iter()
                .map(|v| dim(ctx, v))
                .collect::<Result<Vec<_>>>()?,
        )
    };
    dm::check_nullspace_pivots(&m, pivots.as_deref())?;
    let (r, p) = match &*m {
        Rep::Dense(d) => {
            let (r, p) = d.nullspace_from_rref(pivots.as_deref());
            (Rep::Dense(r), p)
        }
        Rep::Sparse(s) => {
            let (r, p) = s.nullspace_from_rref(pivots.as_deref());
            (Rep::Sparse(r), p)
        }
    };
    Ok(Value::Tuple(vec![out(r), indices(p)]))
}
fn extract(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = read(ctx, &a.value(0))?;
    unwrapped(
        invoke(
            ctx,
            &dm::construct::EXTRACT,
            vec![dm_value(&m), a.value(1), a.value(2)],
        )?,
        m.is_dense(),
    )
}
fn getitem(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let (rows, cols, dense) = ctx
        .host
        .matrix_rep_metadata(&receiver)?
        .ok_or_else(|| NativeError::Core(Error::Type("expected a DDM or SDM".into())))?;
    let wrap = |v: &Value, n: usize| -> Result<usize> {
        let out_of_range = || {
            Error::Index(
                if dense {
                    "list index out of range"
                } else {
                    "index out of range"
                }
                .into(),
            )
        };
        let i = ctx.index(v, "index").map_err(|error| match error {
            NativeError::Core(Error::Overflow(_)) => out_of_range().into(),
            other => other,
        })?;
        let n = n as i64;
        if i < -n || i >= n {
            return Err(out_of_range().into());
        }
        Ok(i.rem_euclid(n) as usize)
    };
    let (i, j) = (wrap(&a.value(1), rows)?, wrap(&a.value(2), cols)?);
    ctx.host
        .matrix_rep_entry(&receiver, i, j)?
        .ok_or_else(|| Error::Type("expected a DDM or SDM".into()).into())
}
fn stack(ctx: &Ctx<'_>, a: &Args, horizontal: bool) -> Result<Value> {
    let m = read(ctx, &a.value(0))?;
    let others = a
        .varargs
        .iter()
        .map(|v| read(ctx, v))
        .collect::<Result<Vec<_>>>()?;
    if others.iter().any(|n| {
        n.dom() != m.dom()
            || (if horizontal {
                n.shape().0 != m.shape().0
            } else {
                n.shape().1 != m.shape().1
            })
    }) {
        return Err(Error::Assertion("".into()).into());
    }
    Ok(match &*m {
        Rep::Dense(d) => {
            let xs = others.iter().map(|m| m.to_dense()).collect::<Vec<_>>();
            out(Rep::Dense(if horizontal {
                d.hstack(&xs)
            } else {
                d.vstack(&xs)
            }))
        }
        Rep::Sparse(s) => {
            let xs = others.iter().map(|m| m.to_sparse()).collect::<Vec<_>>();
            out(Rep::Sparse(if horizontal {
                s.hstack(&xs)
            } else {
                s.vstack(&xs)
            }))
        }
    })
}
macro_rules! constructor_shape {
    ($stat:ident,$class:literal,$module:literal,$name:literal,$params:expr,$dense:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.matrices.", $module, ".", $class, ".", $name),
            $class,
            $params,
            Ty::Any,
            |ctx, a| constructor(ctx, a, $name, $dense),
        )
        .classmethod();
    };
}
macro_rules! simple_shape {
    ($stat:ident,$class:literal,$module:literal,$name:literal,$params:expr,$kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.matrices.", $module, ".", $class, ".", $name),
            $class,
            $params,
            Ty::Any,
            $kernel,
        );
    };
}
macro_rules! stack_shape {
    ($stat:ident,$class:literal,$module:literal,$name:literal,$horizontal:expr) => {
        simple_shape!(
            $stat,
            $class,
            $module,
            $name,
            &[pos("A", Ty::Any), varargs("B", Ty::Any)],
            |ctx, a| stack(ctx, a, $horizontal)
        );
    };
}

pub static DM_FROM_REP: Op = Op::method(
    "DomainMatrix.from_rep",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.from_rep",
    "DomainMatrix",
    &[pos("cls", Ty::Any), pos("rep", Ty::Any)],
    Ty::Any,
    crate::ops::polys_dm_apply75::from_rep,
)
.classmethod()
.borrow_objects();
macro_rules! dm_conversion {
    ($stat:ident,$name:literal,$dense:expr) => {
        pub static $stat: Op = Op::method(
            concat!("DomainMatrix.", $name),
            concat!("sympy.polys.matrices.domainmatrix.DomainMatrix.", $name),
            "DomainMatrix",
            &[pos("self", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let m = dm::this(ctx, a)?;
                Ok(if $dense {
                    out(Rep::Dense(m.to_dense()))
                } else {
                    out(Rep::Sparse(m.to_sparse()))
                })
            },
        );
    };
}
dm_conversion!(DM_TO_DDM, "to_ddm", true);
dm_conversion!(DM_TO_SDM, "to_sdm", false);
pub static DM_TO_DFM_OR_DDM: Op = Op::method(
    "DomainMatrix.to_dfm_or_ddm",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.to_dfm_or_ddm",
    "DomainMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let m = dm::this(ctx, a)?.to_dense();
        if ctx.host.flint_ground_types() && crate::ops::polys_dfm::supports(ctx, &m.dom) {
            return crate::ops::polys_dfm::new(ctx, &m);
        }
        Ok(out(Rep::Dense(m)))
    },
);
constructor_shape!(
    DDM_FROM_DDM,
    "DDM",
    "ddm",
    "from_ddm",
    &[pos("cls", Ty::Any), pos("other", Ty::Any)],
    true
);
constructor_shape!(
    DDM_FROM_DOD,
    "DDM",
    "ddm",
    "from_dod",
    &[
        pos("cls", Ty::Any),
        pos("dod", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
constructor_shape!(
    DDM_FROM_DOK,
    "DDM",
    "ddm",
    "from_dok",
    &[
        pos("cls", Ty::Any),
        pos("dok", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
constructor_shape!(
    DDM_FROM_FLAT_NZ,
    "DDM",
    "ddm",
    "from_flat_nz",
    &[
        pos("cls", Ty::Any),
        pos("elements", Ty::Any),
        pos("data", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
constructor_shape!(
    DDM_ZEROS,
    "DDM",
    "ddm",
    "zeros",
    &[
        pos("cls", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
constructor_shape!(
    DDM_ONES,
    "DDM",
    "ddm",
    "ones",
    &[
        pos("cls", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
constructor_shape!(
    DDM_EYE,
    "DDM",
    "ddm",
    "eye",
    &[
        pos("cls", Ty::Any),
        pos("size", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
constructor_shape!(
    DDM_DIAG,
    "DDM",
    "ddm",
    "diag",
    &[
        pos("cls", Ty::Any),
        pos("values", Ty::Any),
        pos("domain", Ty::Any)
    ],
    true
);
simple_shape!(
    DDM_TO_FLAT_NZ,
    "DDM",
    "ddm",
    "to_flat_nz",
    &[pos("self", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "to_flat_nz")
);
simple_shape!(
    DDM_TO_DFM_OR_DDM,
    "DDM",
    "ddm",
    "to_dfm_or_ddm",
    &[pos("self", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "to_dfm_or_ddm")
);
simple_shape!(
    DDM_FFLU,
    "DDM",
    "ddm",
    "fflu",
    &[pos("self", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "fflu")
);
simple_shape!(
    DDM_QR,
    "DDM",
    "ddm",
    "qr",
    &[pos("self", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "qr")
);
simple_shape!(
    DDM_LU_SOLVE,
    "DDM",
    "ddm",
    "lu_solve",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    |ctx, a| binary_more(ctx, a, "lu_solve")
);
simple_shape!(
    DDM_NULLSPACE_FROM_RREF,
    "DDM",
    "ddm",
    "nullspace_from_rref",
    &[pos("a", Ty::Any), opt("pivots", Ty::Any, Lit::None)],
    |ctx, a| binary_more(ctx, a, "nullspace_from_rref")
);
pub static DDM_GETITEM: Op = Op::method(
    "DDM.getitem",
    "sympy.polys.matrices.ddm.DDM.getitem",
    "DDM",
    &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    Ty::Any,
    getitem,
)
.retain_runtime_result();
simple_shape!(
    DDM_EXTRACT,
    "DDM",
    "ddm",
    "extract",
    &[
        pos("self", Ty::Any),
        pos("rows", Ty::Any),
        pos("cols", Ty::Any)
    ],
    extract
);
stack_shape!(DDM_HSTACK, "DDM", "ddm", "hstack", true);
stack_shape!(DDM_VSTACK, "DDM", "ddm", "vstack", false);
constructor_shape!(
    SDM_FROM_DDM,
    "SDM",
    "sdm",
    "from_ddm",
    &[pos("cls", Ty::Any), pos("ddm", Ty::Any)],
    false
);
constructor_shape!(
    SDM_FROM_DOD,
    "SDM",
    "sdm",
    "from_dod",
    &[
        pos("cls", Ty::Any),
        pos("dod", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    false
);
constructor_shape!(
    SDM_FROM_DOK,
    "SDM",
    "sdm",
    "from_dok",
    &[
        pos("cls", Ty::Any),
        pos("dok", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    false
);
constructor_shape!(
    SDM_FROM_FLAT_NZ,
    "SDM",
    "sdm",
    "from_flat_nz",
    &[
        pos("cls", Ty::Any),
        pos("elements", Ty::Any),
        pos("data", Ty::Any),
        pos("domain", Ty::Any)
    ],
    false
);
constructor_shape!(
    SDM_ZEROS,
    "SDM",
    "sdm",
    "zeros",
    &[
        pos("cls", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    false
);
constructor_shape!(
    SDM_ONES,
    "SDM",
    "sdm",
    "ones",
    &[
        pos("cls", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    false
);
constructor_shape!(
    SDM_EYE,
    "SDM",
    "sdm",
    "eye",
    &[
        pos("cls", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any)
    ],
    false
);
constructor_shape!(
    SDM_DIAG,
    "SDM",
    "sdm",
    "diag",
    &[
        pos("cls", Ty::Any),
        pos("diagonal", Ty::Any),
        pos("domain", Ty::Any),
        opt("shape", Ty::Any, Lit::None)
    ],
    false
);
simple_shape!(
    SDM_TO_FLAT_NZ,
    "SDM",
    "sdm",
    "to_flat_nz",
    &[pos("M", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "to_flat_nz")
);
simple_shape!(
    SDM_TO_DFM_OR_DDM,
    "SDM",
    "sdm",
    "to_dfm_or_ddm",
    &[pos("M", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "to_dfm_or_ddm")
);
simple_shape!(
    SDM_FFLU,
    "SDM",
    "sdm",
    "fflu",
    &[pos("self", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "fflu")
);
simple_shape!(
    SDM_QR,
    "SDM",
    "sdm",
    "qr",
    &[pos("self", Ty::Any)],
    |ctx, a| unary_more(ctx, a, "qr")
);
simple_shape!(
    SDM_LU_SOLVE,
    "SDM",
    "sdm",
    "lu_solve",
    &[pos("A", Ty::Any), pos("b", Ty::Any)],
    |ctx, a| binary_more(ctx, a, "lu_solve")
);
simple_shape!(
    SDM_NULLSPACE_FROM_RREF,
    "SDM",
    "sdm",
    "nullspace_from_rref",
    &[pos("A", Ty::Any), opt("pivots", Ty::Any, Lit::None)],
    |ctx, a| binary_more(ctx, a, "nullspace_from_rref")
);
simple_shape!(
    SDM_GETITEM,
    "SDM",
    "sdm",
    "getitem",
    &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    getitem
);
simple_shape!(
    SDM_EXTRACT,
    "SDM",
    "sdm",
    "extract",
    &[
        pos("self", Ty::Any),
        pos("rows", Ty::Any),
        pos("cols", Ty::Any)
    ],
    extract
);
stack_shape!(SDM_HSTACK, "SDM", "sdm", "hstack", true);
stack_shape!(SDM_VSTACK, "SDM", "sdm", "vstack", false);
