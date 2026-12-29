//! S1: series constructor, indexing and projection policy shared by both adapters.
//! Mathematics remains in bela-series; host calls only supply runtime protocols.
use crate::object::{attr, iter};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_native_concrete_support::slim_ca1_support::{get, items, method, require, tuple};
use bela_series::prelude::*;
use bela_series::{LimitsArg, SeriesClass};

fn none(c: &Ctx<'_>, v: &Value) -> bool {
    c.host.same_object(v, &Value::None)
}
fn arg(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    // sympify_expr's final conversion is strict (e.g. bool and None).
    require(c, &c.sympify(v)?)
}
fn e(c: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    require(c, &a.value(i))
}
fn limits(c: &Ctx<'_>, v: &Value) -> Result<Option<LimitsArg>> {
    if none(c, v) {
        return Ok(None);
    }
    if !c.host.builtin_type_is(v, "str", false)?
        && if c.host.exports_containers() {
            c.host.is_sequence(v)?
        } else {
            attr::has(c, v, "__getitem__")? && attr::has(c, v, "__iter__")?
        }
    {
        let it = iter::of(c, v)?;
        let mut xs = vec![];
        while let Some(x) = c.host.next_item(&it)? {
            xs.push(arg(c, &x)?);
        }
        Ok(Some(LimitsArg::Seq(xs)))
    } else {
        Ok(Some(LimitsArg::Other(arg(c, v)?)))
    }
}
fn seq_new(c: &Ctx<'_>, a: &Args, periodic: bool) -> Result<Value> {
    let x = arg(c, &a.value(0))?;
    let l = limits(c, &a.value(1))?;
    Ok(Value::Expr(if periodic {
        x.context().seq_per_new(&x, l.as_ref())?
    } else {
        x.context().seq_formula_new(&x, l.as_ref())?
    }))
}
fn recursive(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = arg(c, &a.value(0))?;
    let yn = arg(c, &a.value(1))?;
    let n = e(c, a, 2).map_err(|_| {
        Error::Type(format!(
            "recurrence variable must be a symbol, found `{}`",
            c.host.to_str(&a.value(2)).unwrap_or_default()
        ))
    })?;
    let initial = a.value(3);
    let initial = if !none(c, &initial) && c.host.truthy(&initial)? {
        let it = iter::of(c, &initial)?;
        let mut xs = vec![];
        while let Some(x) = c.host.next_item(&it)? {
            xs.push(arg(c, &x)?);
        }
        Some(xs)
    } else {
        None
    };
    let start = if none(c, &a.value(4)) {
        c.core.zero()
    } else {
        arg(c, &a.value(4))?
    };
    Ok(Value::Expr(
        r.context()
            .recursive_seq_new(&r, &yn, &n, initial, &start)?,
    ))
}
fn flatten(c: &Ctx<'_>, v: &Value, out: &mut Vec<Expr>) -> Result<()> {
    if let Ok(e) = require(c, v) {
        out.push(e);
        return Ok(());
    }
    if c.host.builtin_type_is(v, "list", false)?
        || c.host.builtin_type_is(v, "tuple", false)?
        || attr::has(c, v, "__iter__")?
    {
        let it = iter::of(c, v)?;
        while let Some(x) = c.host.next_item(&it)? {
            flatten(c, &x, out)?;
        }
        return Ok(());
    }
    Err(Error::Type("Input must be Sequences or  iterables of Sequences".into()).into())
}
fn seq_op(c: &Ctx<'_>, a: &Args, add: bool) -> Result<Value> {
    let mut xs = vec![];
    for v in &a.varargs {
        flatten(c, v, &mut xs)?;
    }
    let flag = a.value(1);
    let evaluate = if none(c, &flag) {
        bela_core::parameters::evaluate()
    } else {
        c.host.truthy(&flag)?
    };
    Ok(Value::Expr(if add {
        c.core.seq_add_new(xs, evaluate)?
    } else {
        c.core.seq_mul_new(xs, evaluate)?
    }))
}
fn raw(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let class = SeriesClass::from_name(&name)
        .ok_or_else(|| Error::Type(format!("{name} is not a sequence class")))?;
    let xs = a
        .varargs
        .iter()
        .map(|v| arg(c, v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.seq_raw(class, xs)))
}
fn seq_gen(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = e(c, a, 0)?;
    let xs = e.context().seq_gen(&e)?;
    if bela_series::sequences::seq_class(&e).is_some_and(SeriesClass::is_seq_expr_op) {
        tuple(c, xs.into_iter().map(Value::Expr).collect())
    } else {
        Ok(Value::Expr(xs.into_iter().next().expect("one generator")))
    }
}
fn interval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = e(c, a, 0)?;
    let x = e.context().seq_interval(&e)?;
    if bela_series::sequences::seq_class(&e) == Some(SeriesClass::RecursiveSeq) {
        tuple(c, x.args().iter().cloned().map(Value::Expr).collect())
    } else {
        Ok(Value::Expr(x))
    }
}
// Unlike slice.indices, the existing series bindings extract start/stop/step
// in source order, accept a zero step as one for FPS/Fourier, and do not clamp.
fn bound(c: &Ctx<'_>, index: &Value, name: &str) -> Result<Option<i64>> {
    let value = if let Value::Slice(s) = index {
        match name {
            "start" => s.start.clone(),
            "stop" => s.stop.clone(),
            _ => s.step.clone(),
        }
    } else {
        get(c, index, name)?
    };
    if none(c, &value) {
        return Ok(None);
    }
    let n = c.host.index_integer(&value)?;
    n.to_i64()
        .map(Some)
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn getitem(c: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let e = e(c, a, 0)?;
    let core = e.context();
    let index = a.value(1);
    let term = |i| -> Result<Expr> {
        Ok(match kind {
            0 => {
                let pt = core.seq_ith_point(&e, i)?;
                c.detached(|| core.seq_coeff(&e, &pt))?
            }
            1 => c.detached(|| core.fps_term(&e, &core.integer(i)))?,
            _ => core.fourier_term_at(&e, &core.integer(i))?,
        })
    };
    if c.host.builtin_type_is(&index, "int", false)? {
        return Ok(Value::Expr(term(c.index(&index, "index")?)?));
    }
    if !c.host.builtin_type_is(&index, "slice", false)? {
        return Ok(Value::None);
    }
    let start = bound(c, &index, "start")?;
    let stop = bound(c, &index, "stop")?;
    if kind == 0 {
        let step = bound(c, &index, "step")?;
        return Ok(Value::List(
            c.detached(|| core.seq_slice(&e, start, stop, step))?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    let start = start.unwrap_or(0);
    let stop = match stop {
        Some(stop) => stop,
        None if kind == 1 => {
            return Err(Error::Type(
                "'Infinity' object cannot be interpreted as an integer".into(),
            )
            .into());
        }
        None => {
            let length = Value::Expr(core.fourier_length(&e)?);
            let n = method(c, &length, "__index__", vec![])?;
            c.index(&n, "stop")?
        }
    };
    let step = bound(c, &index, "step")?.filter(|s| *s != 0).unwrap_or(1);
    let mut out = vec![];
    let mut i = start;
    while (step > 0 && i < stop) || (step < 0 && i > stop) {
        out.push(Value::Expr(term(i)?));
        i += step;
    }
    Ok(Value::List(out))
}
fn fps_term(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let checked = c.host.strict_bool(&a.value(2), "checked")?;
    let e = e(c, a, 0)?;
    let pt = arg(c, &a.value(1))?;
    Ok(Value::Expr(c.detached(|| {
        if checked || bela_series::formal::fps_class(&e).is_some_and(SeriesClass::is_finite_fps) {
            e.context().fps_term(&e, &pt)
        } else {
            e.context().fps_eval_term(&e, &pt)
        }
    })?))
}
fn fps_binop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let e = e(c, a, 1)?;
    let other = arg(c, &a.value(2))?;
    Ok(Value::Expr(c.detached(|| match name.as_str() {
        "add" => e.context().fps_add(&e, &other),
        "mul" => e.context().fps_mul(&e, &other),
        _ => Err(Error::Unsupported(format!("fps binop {name}"))),
    })?))
}
fn order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = arg(c, &a.value(1))?;
    let vp = if a.varargs.is_empty() {
        None
    } else {
        let first = &a.varargs[0];
        let pairs = c.host.builtin_type_is(first, "tuple", false)?
            || c.host.builtin_type_is(first, "list", false)?
            || c.host.instance_of(first, &Value::Class("Tuple".into()))?;
        let mut vp = vec![];
        for v in &a.varargs {
            if pairs {
                // The old binding first collects the entire pair, then converts.
                let xs = items(c, v)?;
                let [v, p] = xs.as_slice() else {
                    return Err(Error::InvalidArgument(format!(
                        "too many values to unpack (expected 2, got {})",
                        xs.len()
                    ))
                    .into());
                };
                vp.push((arg(c, v)?, arg(c, p)?));
            } else {
                vp.push((arg(c, v)?, c.core.zero()));
            }
        }
        Some(vp)
    };
    Ok(Value::Expr(c.detached(|| c.core.order(&e, vp.as_deref()))?))
}
fn order_in(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = method(c, &a.value(0), "contains", vec![a.value(1)])?;
    if none(c, &r) {
        return Err(Error::Type("contains did not evaluate to a bool".into()).into());
    }
    Ok(Value::Bool(c.host.truthy(&r)?))
}
fn limit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Direction is inspected before any expression is sympified.
    let dir = a.value(4);
    let direction = if c.host.instance_of(&dir, &Value::Class("Symbol".into()))? {
        c.string(&get(c, &dir, "name")?, "dir")?
    } else if c.host.builtin_type_is(&dir, "str", false)? {
        c.string(&dir, "dir")?
    } else {
        return Err(Error::Type(format!(
            "direction must be of type basestring or Symbol, not {}",
            c.host.repr(&c.host.class_of(&dir)?)?
        ))
        .into());
    };
    let e = arg(c, &a.value(1))?;
    let z = arg(c, &a.value(2))?;
    let z0 = arg(c, &a.value(3))?;
    Ok(Value::Expr(
        e.context().limit_node(&e, &z, &z0, &direction)?,
    ))
}
macro_rules! op {
    ($id:ident, $name:literal, [$($p:expr),* $(,)?], $f:expr) => {
        pub static $id: Op = Op::function($name, concat!("sympy_bela._runtime.series.", $name), &[$($p),*], Ty::Any, $f).borrow_objects();
    };
}
op!(
    SEQ_PER,
    "seq_per_new",
    [
        pos("periodical", Ty::Any),
        opt("limits", Ty::Any, Lit::None)
    ],
    |c, a| seq_new(c, a, true)
);
op!(
    SEQ_FORMULA,
    "seq_formula_new",
    [pos("formula", Ty::Any), opt("limits", Ty::Any, Lit::None)],
    |c, a| seq_new(c, a, false)
);
op!(
    RECURSIVE,
    "recursive_seq_new",
    [
        pos("recurrence", Ty::Any),
        pos("yn", Ty::Any),
        pos("n", Ty::Any),
        opt("initial", Ty::Any, Lit::None),
        opt("start", Ty::Any, Lit::None)
    ],
    recursive
);
op!(
    SEQ_ADD,
    "seq_add_new",
    [
        varargs("args", Ty::Any),
        kwonly("evaluate", Ty::Any, Lit::None)
    ],
    |c, a| seq_op(c, a, true)
);
op!(
    SEQ_MUL,
    "seq_mul_new",
    [
        varargs("args", Ty::Any),
        kwonly("evaluate", Ty::Any, Lit::None)
    ],
    |c, a| seq_op(c, a, false)
);
op!(
    SEQ_RAW,
    "seq_raw",
    [pos("name", Ty::Str), varargs("args", Ty::Any)],
    raw
);
op!(SEQ_GEN, "seq_gen", [pos("e", Ty::Any)], seq_gen);
op!(SEQ_INTERVAL, "seq_interval", [pos("e", Ty::Any)], interval);
op!(SEQ_START, "seq_start", [pos("e", Ty::Any)], |c, a| {
    let e = e(c, a, 0)?;
    Ok(Value::Expr(e.context().seq_start(&e)?))
});
op!(SEQ_STOP, "seq_stop", [pos("e", Ty::Any)], |c, a| {
    let e = e(c, a, 0)?;
    Ok(Value::Expr(e.context().seq_stop(&e)?))
});
op!(SEQ_LENGTH, "seq_length", [pos("e", Ty::Any)], |c, a| {
    let e = e(c, a, 0)?;
    Ok(Value::Expr(e.context().seq_length(&e)?))
});
op!(
    SEQ_VARIABLES,
    "seq_variables",
    [pos("e", Ty::Any)],
    |c, a| tuple(
        c,
        bela_series::sequences::variables(&e(c, a, 0)?)
            .into_iter()
            .map(Value::Expr)
            .collect()
    )
);
op!(
    SEQ_POINT,
    "seq_ith_point",
    [pos("e", Ty::Any), pos("i", Ty::Int)],
    |c, a| {
        let i = a.int(c, 1)?;
        let e = e(c, a, 0)?;
        Ok(Value::Expr(e.context().seq_ith_point(&e, i)?))
    }
);
op!(
    SEQ_ITEM,
    "seq_getitem",
    [pos("e", Ty::Any), pos("index", Ty::Any)],
    |c, a| getitem(c, a, 0)
);
op!(
    FPS_ITEM,
    "fps_getitem",
    [pos("e", Ty::Any), pos("index", Ty::Any)],
    |c, a| getitem(c, a, 1)
);
op!(
    FOURIER_ITEM,
    "fourier_getitem",
    [pos("e", Ty::Any), pos("index", Ty::Any)],
    |c, a| getitem(c, a, 2)
);
op!(
    FPS_TERM,
    "fps_term",
    [
        pos("e", Ty::Any),
        pos("pt", Ty::Any),
        pos("checked", Ty::Any)
    ],
    fps_term
);
op!(FPS_INFINITE, "fps_infinite", [pos("e", Ty::Any)], |c, a| {
    let e = e(c, a, 0)?;
    Ok(Value::Expr(c.detached(|| e.context().fps_infinite(&e))?))
});
op!(
    FPS_POW,
    "fps_pow_x",
    [pos("e", Ty::Any), pos("term", Ty::Any)],
    |c, a| {
        let e = e(c, a, 0)?;
        let t = arg(c, &a.value(1))?;
        Ok(Value::Expr(e.context().fps_pow_x(&t, &e.args()[1])))
    }
);
op!(
    FPS_BINOP,
    "fps_binop",
    [
        pos("name", Ty::Str),
        pos("e", Ty::Any),
        pos("other", Ty::Any)
    ],
    fps_binop
);
op!(FPS_NEG, "fps_neg", [pos("e", Ty::Any)], |c, a| {
    let e = e(c, a, 0)?;
    Ok(Value::Expr(c.detached(|| e.context().fps_neg(&e))?))
});
op!(
    FPS_TERMS,
    "fps_finite_terms",
    [pos("e", Ty::Any), pos("n", Ty::Int)],
    |c, a| {
        let n = a.int(c, 1)?;
        let e = e(c, a, 0)?;
        Ok(Value::Expr(
            c.detached(|| e.context().fps_finite_terms(&e, n))?,
        ))
    }
);
op!(
    FPS_FUNCTION,
    "fps_finite_function",
    [pos("e", Ty::Any)],
    |c, a| {
        let e = e(c, a, 0)?;
        Ok(Value::Expr(e.context().fps_finite_function(&e)?))
    }
);
op!(
    FOURIER_NEW,
    "finite_fourier_series_new",
    [
        pos("f", Ty::Any),
        pos("limits", Ty::Any),
        pos("exprs", Ty::Any)
    ],
    |c, a| {
        let f = arg(c, &a.value(0))?;
        let l = arg(c, &a.value(1))?;
        let e = arg(c, &a.value(2))?;
        Ok(Value::Expr(c.detached(|| {
            f.context().finite_fourier_series_new(&f, &l, &e)
        })?))
    }
);
op!(
    FOURIER_INTERVAL,
    "fourier_interval",
    [pos("e", Ty::Any)],
    |c, a| {
        let e = e(c, a, 0)?;
        Ok(Value::Expr(e.context().fourier_interval(&e)?))
    }
);
op!(
    FOURIER_LENGTH,
    "fourier_length",
    [pos("e", Ty::Any)],
    |c, a| {
        let e = e(c, a, 0)?;
        Ok(Value::Expr(e.context().fourier_length(&e)?))
    }
);
op!(
    FOURIER_TERM,
    "fourier_term",
    [pos("e", Ty::Any), pos("pt", Ty::Any)],
    |c, a| {
        let e = e(c, a, 0)?;
        let p = arg(c, &a.value(1))?;
        Ok(Value::Expr(
            c.detached(|| e.context().fourier_term_at(&e, &p))?,
        ))
    }
);
op!(
    FOURIER_ADD,
    "fourier_add",
    [pos("e", Ty::Any), pos("other", Ty::Any)],
    |c, a| {
        let e = e(c, a, 0)?;
        let o = arg(c, &a.value(1))?;
        Ok(c.detached(|| e.context().fourier_add(&e, &o))?
            .map_or(Value::None, Value::Expr))
    }
);
op!(
    ORDER_NEW,
    "order_new",
    [
        pos("_cls", Ty::Any),
        pos("expr", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs")
    ],
    order
);
op!(
    ORDER_IN,
    "order_in",
    [pos("o", Ty::Any), pos("other", Ty::Any)],
    order_in
);
op!(
    LIMIT_NEW,
    "limit_new",
    [
        pos("_cls", Ty::Any),
        pos("e", Ty::Any),
        pos("z", Ty::Any),
        pos("z0", Ty::Any),
        opt("dir", Ty::Any, Lit::Str("+"))
    ],
    limit
);
crate::register_ops! {
    SEQ_PER, SEQ_FORMULA, RECURSIVE, SEQ_ADD, SEQ_MUL, SEQ_RAW, SEQ_GEN, SEQ_INTERVAL,
    SEQ_START, SEQ_STOP, SEQ_LENGTH, SEQ_VARIABLES, SEQ_POINT, SEQ_ITEM,
    FPS_ITEM, FOURIER_ITEM, FPS_TERM, FPS_INFINITE, FPS_POW, FPS_BINOP, FPS_NEG, FPS_TERMS, FPS_FUNCTION,
    FOURIER_NEW, FOURIER_INTERVAL, FOURIER_LENGTH, FOURIER_TERM, FOURIER_ADD, ORDER_NEW, ORDER_IN, LIMIT_NEW,
}
