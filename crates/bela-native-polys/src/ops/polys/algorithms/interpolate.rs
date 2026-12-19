//! `interpolate`, `rational_interpolate` (`sympy.polys.polyfuncs`) and
//! `interpolating_poly` (`sympy.polys.specialpolys`), with SymPy's reading
//! of the data (a dict, a sequence of points or of values) over the
//! engine's Lagrange polynomial.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyfuncsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Error, Expr, Number};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static INTERPOLATE: Op = Op::function(
    "interpolate",
    "sympy.polys.polyfuncs.interpolate",
    &[pos("data", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    interpolate,
);

fn index_error(msg: &str) -> NativeError {
    NativeError::Core(Error::Index(msg.into()))
}

fn len_error(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    NativeError::Core(Error::Type(format!(
        "object of type '{}' has no len()",
        ctx.host.type_name(v)
    )))
}

/// Python's `a == b` of a data key and `x`.
fn same(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    match (a, b) {
        (Value::Expr(x), Value::Expr(y)) => Ok(x == y),
        _ => ctx.host.eq(a, b),
    }
}

fn interpolate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (data, x) = (a.value(0), a.value(1));
    let items = match &data {
        Value::List(xs) | Value::Tuple(xs) => Items::Sequence(xs.clone()),
        Value::Dict(kv) => Items::Mapping(kv.clone()),
        Value::Foreign(_) | Value::Str(_) | Value::Set(_) => {
            ctx.items(&data)?.ok_or_else(|| len_error(ctx, &data))?
        }
        _ => return Err(len_error(ctx, &data)),
    };
    let (xs, ys) = match items {
        Items::Mapping(kv) => {
            for (k, v) in &kv {
                if same(ctx, k, &x)? {
                    return ctx.sympify(v);
                }
            }
            kv.into_iter().unzip()
        }
        Items::Set(_) => {
            return Err(NativeError::Core(Error::Type(
                "'set' object is not subscriptable".into(),
            )));
        }
        Items::Sequence(seq) => {
            let Some(first) = seq.first() else {
                return Err(index_error(match data {
                    Value::Tuple(_) => "tuple index out of range",
                    _ => "list index out of range",
                }));
            };
            if matches!(first, Value::Tuple(_)) {
                // `X, Y = list(zip(*data))`
                let mut xs = vec![];
                let mut ys = vec![];
                let mut width = usize::MAX;
                let points: Vec<Vec<Value>> = seq
                    .iter()
                    .map(|p| match p {
                        Value::List(v) | Value::Tuple(v) => Ok(v.clone()),
                        v => match ctx.items(v)? {
                            Some(Items::Sequence(v)) => Ok(v),
                            _ => Err(NativeError::Core(Error::Type(format!(
                                "'{}' object is not iterable",
                                ctx.host.type_name(v)
                            )))),
                        },
                    })
                    .collect::<Result<_>>()?;
                for p in &points {
                    width = width.min(p.len());
                }
                if width != 2 {
                    return Err(NativeError::Core(Error::InvalidArgument(if width < 2 {
                        format!("not enough values to unpack (expected 2, got {width})")
                    } else {
                        format!("too many values to unpack (expected 2, got {width})")
                    })));
                }
                for p in points {
                    xs.push(p[0].clone());
                    ys.push(p[1].clone());
                }
                for (xi, yi) in xs.iter().zip(&ys) {
                    if same(ctx, xi, &x)? {
                        return ctx.sympify(yi);
                    }
                }
                (xs, ys)
            } else {
                let n = seq.len();
                // `x in range(1, n + 1)`, then `data[x - 1]`.
                let hit = match &x {
                    Value::Int(i) => i.to_i64(),
                    Value::Bool(b) => Some(i64::from(*b)),
                    Value::Expr(e) => match e.as_number() {
                        Some(Number::Integer(i)) => i.to_i64(),
                        _ => None,
                    },
                    Value::Float(f) if f.fract() == 0.0 && (1.0..=n as f64).contains(f) => {
                        return Err(NativeError::Core(Error::Type(format!(
                            "{} indices must be integers or slices, not float",
                            if matches!(data, Value::Tuple(_)) {
                                "tuple"
                            } else {
                                "list"
                            }
                        ))));
                    }
                    _ => None,
                };
                if let Some(i) = hit.filter(|i| (1..=n as i64).contains(i)) {
                    return ctx.sympify(&seq[(i - 1) as usize]);
                }
                let xs = (1..=n as i64).map(Value::int).collect();
                (xs, seq)
            }
        }
    };
    let sym =
        |vs: &[Value]| -> Result<Vec<Expr>> { vs.iter().map(|v| ctx.sympify_expr(v)).collect() };
    let (xs, ys) = (sym(&xs)?, sym(&ys)?);
    let x = ctx.sympify_expr(&x)?;
    Ok(Value::Expr(ctx.core.interpolate(Some(&xs), &ys, &x)?))
}

pub static INTERPOLATING_POLY: Op = Op::function(
    "interpolating_poly",
    "sympy.polys.specialpolys.interpolating_poly",
    &[
        pos("n", Ty::Any),
        pos("x", Ty::Any),
        opt("X", Ty::Any, Lit::Str("x")),
        opt("Y", Ty::Any, Lit::Str("y")),
    ],
    Ty::Any,
    interpolating_poly,
);

/// `X`: `symbols('X0:n')` of a string (named, not checked against `x`),
/// else its items.
fn points(ctx: &Ctx<'_>, v: &Value, n: i64) -> Result<(Vec<Expr>, bool, &'static str)> {
    if let Some(s) = ctx.string_value(v) {
        if n < 0 {
            // A negative end is parsed by the named-point syntax before the
            // empty interpolation loop. Explicit point sequences skip this.
            let op = &crate::ops::symbols::SYMBOLS;
            let args = crate::bind::bind(
                op,
                vec![Value::str(&format!("{s}:{n}"))],
                Vec::<(String, Value)>::new(),
            )?;
            op.run(ctx, &args)?;
        }
        return Ok((
            (0..n.max(0))
                .map(|i| ctx.core.symbol(&format!("{s}{i}")))
                .collect(),
            true,
            "tuple",
        ));
    }
    let (items, kind) = match v {
        Value::List(xs) => (xs.clone(), "list"),
        Value::Tuple(xs) => (xs.clone(), "tuple"),
        v => match ctx.items(v)? {
            Some(Items::Sequence(xs)) => (xs, "list"),
            _ => {
                return Err(NativeError::Core(Error::Type(format!(
                    "sympy.core.containers.Tuple() argument after * must be an iterable, not {}",
                    ctx.host.type_name(v)
                ))));
            }
        },
    };
    Ok((
        items
            .iter()
            .map(|x| ctx.sympify_expr(x))
            .collect::<Result<_>>()?,
        false,
        kind,
    ))
}

fn interpolating_poly(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `range(n)`
    let nv = a.value(0);
    let n = match &nv {
        Value::Int(i) => i.to_i64(),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => i.to_i64(),
            _ => None,
        },
        _ => None,
    }
    .ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            ctx.host.type_name(&nv)
        )))
    })?;
    let core = ctx.core;
    // `ok = getattr(x, 'free_symbols', None)`: the points are read (and
    // checked) only while it is truthy.
    let x = match a.value(1) {
        Value::Expr(e) if !core.free_symbols(&e).is_empty() => e,
        _ => {
            return Err(NativeError::Core(Error::InvalidArgument(
                "\nExpecting symbol for x that does not appear in X or Y. Use\n`interpolate(list(zip(X, Y)), x)` instead.".into(),
            )));
        }
    };
    let (xs, xn, xkind) = points(ctx, &a.value(2), n)?;
    let (ys, yn, _) = points(ctx, &a.value(3), n)?;
    core.interpolating_poly_check(&x, (&xs, xn), (&ys, yn))?;
    let n = n.max(0) as usize;
    if xs.len() < n {
        // `X[i]` past its end.
        return Err(index_error(&format!("{xkind} index out of range")));
    }
    // `zip(coeffs, Y)` stops at the shorter.
    Ok(Value::Expr(core.lagrange_terms(&x, &xs[..n], &ys)?))
}

pub static RATIONAL_INTERPOLATE: Op = Op::function(
    "rational_interpolate",
    "sympy.polys.polyfuncs.rational_interpolate",
    &[
        pos("data", Ty::Any),
        pos("degnum", Ty::Any),
        opt("X", Ty::Any, Lit::Name("x")),
    ],
    Ty::Any,
    rational_interpolate,
);

fn rational_interpolate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let core = ctx.core;
    let data = a.value(0);
    let pts = match &data {
        Value::List(xs) | Value::Tuple(xs) => xs.clone(),
        v => match ctx.items(v)? {
            Some(Items::Sequence(xs)) | Some(Items::Set(xs)) => xs,
            Some(Items::Mapping(kv)) => kv.into_iter().map(|(k, _)| k).collect(),
            None => {
                return Err(NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                ))));
            }
        },
    };
    // `xdata, ydata = list(zip(*data))`
    let mut xd = vec![];
    let mut yd = vec![];
    let rows: Vec<Vec<Value>> = pts
        .iter()
        .map(|p| match p {
            Value::List(v) | Value::Tuple(v) => Ok(v.clone()),
            v => match ctx.items(v)? {
                Some(Items::Sequence(v)) => Ok(v),
                _ => Err(NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(v)
                )))),
            },
        })
        .collect::<Result<_>>()?;
    let width = rows.iter().map(Vec::len).min().unwrap_or(0);
    if width != 2 {
        return Err(NativeError::Core(Error::InvalidArgument(if width < 2 {
            format!("not enough values to unpack (expected 2, got {width})")
        } else {
            format!("too many values to unpack (expected 2, got {width})")
        })));
    }
    for r in &rows {
        xd.push(ctx.sympify_expr(&r[0])?);
        yd.push(ctx.sympify_expr(&r[1])?);
    }
    let degnum = ctx.index(&a.value(1), "degnum")?;
    let k = xd.len() as i64 - degnum - 1;
    if k < 0 {
        return Err(NativeError::Core(Error::Polynomial(
            "OptionError: Too few values for the required degree.".into(),
        )));
    }
    let (degnum, k) = (degnum as usize, k as usize);
    let (nr, nc) = (degnum + k + 1, degnum + k + 2);
    let mut c = vec![vec![core.one(); nc]; nr];
    for j in 0..degnum.max(k) {
        for i in 0..nr {
            c[i][j + 1] = core.mul([c[i][j].clone(), xd[i].clone()])?;
        }
    }
    for j in 0..=k {
        for i in 0..nr {
            c[i][degnum + k + 1 - j] =
                core.neg(&core.mul([c[i][k - j].clone(), yd[i].clone()])?)?;
        }
    }
    let m = bela_core::matrix_data::Matrix::new(nr, nc, c.into_iter().flatten().collect());
    let ns = crate::bind::run_op(
        ctx,
        crate::find("MatrixBase.nullspace").expect("registered N17 operation"),
        vec![crate::owner::native_construct(
            "matrix.result",
            crate::owner::snapshot("matrix.storage-read", m),
            &[Value::str("MutableDense")],
        )],
        vec![],
    )?;
    let first = match ns {
        Value::List(v) => v.into_iter().next(),
        _ => None,
    }
    .ok_or_else(|| index_error("list index out of range"))?;
    let r = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
        ctx.core,
        ctx.host,
        "matrix.data",
        &first,
    )?;
    let x = match a.value(2) {
        Value::Builtin("x") => core.symbol("x"),
        v => ctx.sympify_expr(&v)?,
    };
    let entry = |i: usize| r.data[i].clone();
    let pw = |i: usize| core.pow(&x, &core.integer(i as i64));
    let mut num = vec![];
    for i in 0..=degnum {
        num.push(core.mul([entry(i), pw(i)?])?);
    }
    let mut den = vec![];
    for i in 0..=k {
        den.push(core.mul([entry(i + degnum + 1), pw(i)?])?);
    }
    Ok(Value::Expr(core.div(&core.add(num)?, &core.add(den)?)?))
}
