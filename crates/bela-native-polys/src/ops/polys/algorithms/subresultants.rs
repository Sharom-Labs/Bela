//! `sympy.polys.subresultants_qq_zz` over
//! `bela_resultants::subresultants_qq_zz`: Sylvester's and Bézout's
//! matrices (`MutableDenseMatrix` results) and the Euclidean, Sturmian and
//! subresultant remainder sequences (lists of expressions).
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_resultants::prelude::SubresultantsQqZzAmvContext as _;
use bela_resultants::prelude::SubresultantsQqZzMatricesContext as _;
use bela_resultants::prelude::SubresultantsQqZzSturmContext as _;
use bela_resultants::prelude::SubresultantsQqZzVvContext as _;
#[allow(unused_imports)]
use bela_resultants::prelude::*;

use num_traits::ToPrimitive;

use bela_core::{Error, Expr};
use bela_resultants::subresultants_qq_zz::Rows;
use bela_resultants::subresultants_qq_zz::vv;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

fn matrix(m: Rows) -> Value {
    let rows = m.nrows();
    let data = m.rows.into_iter().flatten().collect();
    let m = bela_core::matrix_data::Matrix::new(rows, m.cols, data);
    crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot("matrix.storage-read", m),
        &[Value::str("MutableDense")],
    )
}

fn list(v: Vec<Expr>) -> Value {
    Value::List(v.into_iter().map(Value::Expr).collect())
}

fn three(ctx: &Ctx<'_>, a: &Args) -> Result<(Expr, Expr, Expr)> {
    Ok((
        ctx.sympify_expr(&a.value(0))?,
        ctx.sympify_expr(&a.value(1))?,
        ctx.sympify_expr(&a.value(2))?,
    ))
}

fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

macro_rules! sequence {
    ($($stat:ident $name:ident ($p:literal, $q:literal) => $method:ident;)*) => {$(
        pub static $stat: Op = Op::function(
            stringify!($name),
            concat!("sympy.polys.subresultants_qq_zz.", stringify!($name)),
            &[pos($p, Ty::Any), pos($q, Ty::Any), pos("x", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let (p, q, x) = three(ctx, a)?;
                let core = ctx.core;
                Ok(list(ctx.detached(|| core.$method(&p, &q, &x))?))
            },
        );
    )*};
}

sequence! {
    SUBRESULTANTS_SYLV subresultants_sylv ("f", "g") => subresultants_sylv;
    MODIFIED_SUBRESULTANTS_SYLV modified_subresultants_sylv ("f", "g") => modified_subresultants_sylv;
    SUBRESULTANTS_BEZOUT subresultants_bezout ("p", "q") => subresultants_bezout;
    MODIFIED_SUBRESULTANTS_BEZOUT modified_subresultants_bezout ("p", "q") => modified_subresultants_bezout;
    STURM_Q sturm_q ("p", "q") => sturm_q;
    EUCLID_PG euclid_pg ("p", "q") => euclid_pg;
    EUCLID_Q euclid_q ("p", "q") => euclid_q;
    EUCLID_AMV euclid_amv ("f", "g") => euclid_amv;
    MODIFIED_SUBRESULTANTS_PG modified_subresultants_pg ("p", "q") => modified_subresultants_pg;
    SUBRESULTANTS_PG subresultants_pg ("p", "q") => subresultants_pg;
    SUBRESULTANTS_AMV_Q subresultants_amv_q ("p", "q") => subresultants_amv_q;
    MODIFIED_SUBRESULTANTS_AMV modified_subresultants_amv ("p", "q") => modified_subresultants_amv;
    SUBRESULTANTS_REM subresultants_rem ("p", "q") => subresultants_rem;
    SUBRESULTANTS_VV_2 subresultants_vv_2 ("p", "q") => subresultants_vv_2;
}

pub static SUBRESULTANTS_AMV: Op = Op::function(
    "subresultants_amv",
    "sympy.polys.subresultants_qq_zz.subresultants_amv",
    &[pos("f", Ty::Any), pos("g", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        use bela_resultants::subresultants_qq_zz::amv::SubresultantItem;
        let (f, g, x) = three(ctx, a)?;
        let core = ctx.core;
        let sequence = ctx.detached(|| core.subresultants_amv_items(&f, &g, &x))?;
        Ok(Value::List(
            sequence
                .into_iter()
                .map(|item| match item {
                    SubresultantItem::FirstInput => a.value(0),
                    SubresultantItem::SecondInput => a.value(1),
                    SubresultantItem::Computed(expression) => Value::Expr(expression),
                })
                .collect(),
        ))
    },
)
.borrow_objects();

macro_rules! scalar {
    ($($stat:ident $name:ident ($p:literal, $q:literal) => $method:ident;)*) => {$(
        pub static $stat: Op = Op::function(
            stringify!($name),
            concat!("sympy.polys.subresultants_qq_zz.", stringify!($name)),
            &[pos($p, Ty::Any), pos($q, Ty::Any), pos("x", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let (p, q, x) = three(ctx, a)?;
                Ok(Value::Expr(ctx.core.$method(&p, &q, &x)?))
            },
        );
    )*};
}

scalar! {
    RES res ("f", "g") => sr_res;
    RES_Z res_z ("f", "g") => res_z;
    REM_Z rem_z ("p", "q") => rem_z;
    QUO_Z quo_z ("p", "q") => quo_z;
}

pub static RES_Q: Op = Op::function(
    "res_q",
    "sympy.polys.subresultants_qq_zz.res_q",
    &[pos("f", Ty::Any), pos("g", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (f, g, x) = three(ctx, a)?;
        Ok(match ctx.core.res_q_with_literal_zero(&f, &g, &x)? {
            Some(value) => Value::Expr(value),
            None => Value::int(0),
        })
    },
);

pub static SYLVESTER: Op = Op::function(
    "sylvester",
    "sympy.polys.subresultants_qq_zz.sylvester",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        pos("x", Ty::Any),
        opt("method", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    |ctx, a| {
        let method = ctx.index(&a.value(3), "method")?;
        let (f, g, x) = three(ctx, a)?;
        let core = ctx.core;
        Ok(matrix(ctx.detached(|| core.sylvester(&f, &g, &x, method))?))
    },
);

pub static BEZOUT: Op = Op::function(
    "bezout",
    "sympy.polys.subresultants_qq_zz.bezout",
    &[
        pos("p", Ty::Any),
        pos("q", Ty::Any),
        pos("x", Ty::Any),
        opt("method", Ty::Any, Lit::Str("bz")),
    ],
    Ty::Any,
    |ctx, a| {
        let prs = ctx.string_value(&a.value(3)).as_deref() == Some("prs");
        let (p, q, x) = three(ctx, a)?;
        let core = ctx.core;
        let m = ctx.detached(|| core.bezout(&p, &q, &x, prs))?;
        // `p * q.subs({x: y}) - p.subs({x: y}) * q`: a Python number has
        // no `subs` (past the small cases, which don't substitute).
        let no_subs = [a.value(1), a.value(0)]
            .into_iter()
            .find(|v| matches!(v, Value::Int(_) | Value::Float(_) | Value::Bool(_)));
        if let Some(o) = no_subs
            && (m.nrows() > 1 || m.rows.first().is_some_and(|r| !r[0].is_zero()))
        {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'subs'",
                ctx.host.type_name(&o)
            ))));
        }
        Ok(matrix(m))
    },
);

pub static BACKWARD_EYE: Op = Op::function(
    "backward_eye",
    "sympy.polys.subresultants_qq_zz.backward_eye",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = super::dense::usize_arg(ctx, &a.value(0), "n")?;
        Ok(matrix(ctx.core.backward_eye(n)))
    },
);

pub static COMPUTE_SIGN: Op = Op::function(
    "compute_sign",
    "sympy.polys.subresultants_qq_zz.compute_sign",
    &[pos("base", Ty::Any), pos("expo", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let base = ctx.sympify_expr(&a.value(0))?;
        let expo = ctx.index(&a.value(1), "expo")?;
        // `if sign(base) == 1: return 1` (a Python int); otherwise `sb` or
        // `-sb`.
        if ctx.core.compute_sign(&base, 1).is_one() {
            return Ok(Value::int(1));
        }
        Ok(Value::Expr(ctx.core.compute_sign(&base, expo)))
    },
);

fn seq_x(ctx: &Ctx<'_>, a: &Args) -> Result<(Vec<Expr>, Expr)> {
    let seq = items(ctx, &a.value(0))?
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok((seq, ctx.sympify_expr(&a.value(1))?))
}

pub static SIGN_SEQ: Op = Op::function(
    "sign_seq",
    "sympy.polys.subresultants_qq_zz.sign_seq",
    &[pos("poly_seq", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (seq, x) = seq_x(ctx, a)?;
        Ok(list(ctx.core.sign_seq(&seq, &x)?))
    },
);

pub static PROCESS_MATRIX_OUTPUT: Op = Op::function(
    "process_matrix_output",
    "sympy.polys.subresultants_qq_zz.process_matrix_output",
    &[pos("poly_seq", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (seq, x) = seq_x(ctx, a)?;
        if seq.len() < 2 {
            return Err(NativeError::Core(Error::Index(
                "list index out of range".into(),
            )));
        }
        Ok(list(ctx.core.process_matrix_output(&seq, &x)?))
    },
);

macro_rules! with_method {
    ($($stat:ident $name:ident => $method:ident;)*) => {$(
        pub static $stat: Op = Op::function(
            stringify!($name),
            concat!("sympy.polys.subresultants_qq_zz.", stringify!($name)),
            &[
                pos("p", Ty::Any),
                pos("q", Ty::Any),
                pos("x", Ty::Any),
                opt("method", Ty::Any, Lit::Int(0)),
            ],
            Ty::Any,
            |ctx, a| {
                let method = ctx.index(&a.value(3), "method")?;
                let (p, q, x) = three(ctx, a)?;
                let core = ctx.core;
                Ok(list(ctx.detached(|| core.$method(&p, &q, &x, method))?))
            },
        );
    )*};
}

with_method! {
    STURM_PG sturm_pg => sturm_pg;
    STURM_AMV sturm_amv => sturm_amv;
}

/// `subresultants_vv(p, q, x, method=0)`; a nonzero `method` also prints
/// the triangularized matrix in SymPy, which isn't supported.
pub static SUBRESULTANTS_VV: Op = Op::function(
    "subresultants_vv",
    "sympy.polys.subresultants_qq_zz.subresultants_vv",
    &[
        pos("p", Ty::Any),
        pos("q", Ty::Any),
        pos("x", Ty::Any),
        opt("method", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |ctx, a| {
        if ctx.index(&a.value(3), "method")? != 0 {
            return Err(NativeError::Core(Error::NotImplemented(
                "subresultants_vv with a nonzero method (printing the matrix)".into(),
            )));
        }
        let (p, q, x) = three(ctx, a)?;
        let core = ctx.core;
        Ok(list(ctx.detached(|| core.subresultants_vv(&p, &q, &x))?))
    },
);

/// `rotate_r`/`rotate_l` of a list (a list) or a row of a matrix (a
/// `Matrix([ll])`).
fn rotate(ctx: &Ctx<'_>, a: &Args, right: bool) -> Result<Value> {
    let l = a.value(0);
    // `for i in range(k)`: no steps for k <= 0; whole turns change nothing.
    let k = ctx.index_big(&a.value(1), "k")?;
    let matrix_arg = crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", &l)
        || crate::owner::native_result(&(l));
    let xs: Vec<Value> = if matrix_arg {
        crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
            ctx.core,
            ctx.host,
            "matrix.data",
            &l,
        )?
        .data
        .into_iter()
        .map(Value::Expr)
        .collect()
    } else {
        items(ctx, &l)?
    };
    if xs.is_empty() {
        return Ok(Value::List(vec![]));
    }
    let n = xs.len();
    let period = if right { n } else { (n - 1).max(1) };
    let steps = if k.sign() == num_bigint::Sign::Plus {
        (k % num_bigint::BigInt::from(period))
            .to_usize()
            .unwrap_or(0)
    } else {
        0
    };
    let r = if right {
        vv::rotate_r(&xs, steps)
    } else {
        vv::rotate_l(&xs, steps)
    };
    // `ll if isinstance(L, list) else Matrix([ll])`
    if matches!(l, Value::List(_)) {
        return Ok(Value::List(r));
    }
    let r = r
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let n = r.len();
    Ok(matrix(Rows {
        rows: vec![r],
        cols: n,
    }))
}

pub static ROTATE_R: Op = Op::function(
    "rotate_r",
    "sympy.polys.subresultants_qq_zz.rotate_r",
    &[pos("L", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    |ctx, a| rotate(ctx, a, true),
);

pub static ROTATE_L: Op = Op::function(
    "rotate_l",
    "sympy.polys.subresultants_qq_zz.rotate_l",
    &[pos("L", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    |ctx, a| rotate(ctx, a, false),
);

fn native_row(c: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Expr>>> {
    if !matches!(v, Value::Foreign(_))
        && (crate::owner::native_result(&(v))
            || crate::owner::boolean_host(c.host, "matrix.call.is_explicit_matrix", v))
    {
        return Ok(Some(
            crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
                c.core,
                c.host,
                "matrix.data",
                v,
            )?
            .data,
        ));
    }
    Ok(None)
}
fn row_item(c: &Ctx<'_>, row: &Value, native: &Option<Vec<Expr>>, i: usize) -> Result<Value> {
    if let Some(native) = native {
        return native
            .get(i)
            .cloned()
            .map(Value::Expr)
            .ok_or_else(|| Error::Index("index out of range".into()).into());
    }
    c.host.item_object(c, row, &Value::int(i as i64))
}
pub static ROW2POLY: Op = Op::function(
    "row2poly",
    "sympy.polys.subresultants_qq_zz.row2poly",
    &[pos("row", Ty::Any), pos("deg", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let row = a.value(0);
        let native = native_row(c, &row)?;
        let len = if let Some(native) = &native {
            native.len()
        } else {
            c.host.sequence_len(&row)?
        };
        let mut start = 0;
        while c
            .host
            .eq(&row_item(c, &row, &native, start)?, &Value::int(0))?
        {
            start += 1;
        }
        let count = crate::raw_ops::binary(c, crate::Arith::Add, &a.value(1), &Value::int(1))?;
        let count = c.host.index_integer(&count)?.to_big();
        let count = if count < num_bigint::BigInt::from(0) {
            0
        } else {
            count.to_usize().unwrap_or(usize::MAX)
        };
        let mut coefficients = vec![];
        // The first access at len raises before any later range indices.
        // Bound huge arbitrary-precision ranges without narrowing their index.
        if start <= len {
            for offset in 0..count.min(len - start + 1) {
                coefficients.push(row_item(c, &row, &native, start + offset)?);
            }
        }
        let constructor = &super::poly_new::POLY_FROM_LIST;
        let args = crate::bind(
            constructor,
            vec![
                Value::Class("Poly".into()),
                Value::List(coefficients),
                a.value(2),
            ],
            Vec::<(&str, Value)>::new(),
        )?;
        constructor.run(c, &args)
    },
)
.borrow_objects();
pub static FIND_DEGREE: Op = Op::function(
    "find_degree",
    "sympy.polys.subresultants_qq_zz.find_degree",
    &[pos("M", Ty::Any), pos("deg_f", Ty::Any)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        let native_getitem =
            crate::owner::boolean_host(c.host, "matrix.call.matrix_native_getitem", &value);
        let cached = if crate::owner::native_result(&(value)) || !native_getitem {
            None
        } else {
            Some(
                crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
                    c.core,
                    c.host,
                    "matrix.data",
                    &value,
                )?,
            )
        };
        let owned = if crate::owner::native_result(&value) {
            Some(crate::owner::data::<bela_core::matrix_data::Matrix>(
                c,
                "matrix.data",
                &value,
            )?)
        } else {
            None
        };
        let (rows, cols) = match (&owned, &cached) {
            (Some(m), _) => (m.rows, m.cols),
            (_, Some(m)) => (m.rows, m.cols),
            _ => crate::owner::data_host::<(usize, usize), _>(
                c.core,
                c.host,
                "matrix.call.matrix_dimensions",
                &value,
            )?,
        };
        let mut degree = a.value(1);
        for col in 0..cols {
            let item = if native_getitem {
                let matrix = match &owned {
                    Some(m) => m,
                    _ => cached.as_ref().expect("native matrix"),
                };
                matrix
                    .data
                    .get(rows.saturating_sub(1) * cols + col)
                    .cloned()
                    .map(Value::Expr)
                    .ok_or_else(|| Error::Index("Index out of range: a[-1]".into()))?
            } else {
                c.host.item_object(
                    c,
                    &value,
                    &Value::Tuple(vec![Value::int(rows as i64 - 1), Value::int(col as i64)]),
                )?
            };
            if c.host.eq(&item, &Value::int(0))? {
                degree = crate::raw_ops::binary(c, crate::Arith::Sub, &degree, &Value::int(1))?;
            } else {
                return Ok(if c.host.compare(">", &Value::int(0), &degree)? {
                    Value::int(0)
                } else {
                    degree
                });
            }
        }
        Ok(Value::None)
    },
)
.borrow_objects();
crate::register_ops! {ROW2POLY,FIND_DEGREE,}
