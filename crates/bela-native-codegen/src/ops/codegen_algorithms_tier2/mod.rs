//! Newton code ASTs use the existing portable algorithms and live caller protocols.
use super::codegen_ast_tier2::arguments::{NativeEnv, argument};
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_codegen::CodegenClass;
use bela_codegen::algorithms;
use bela_codegen::codegen_class;

const HOME: &str = "sympy.codegen.algorithms";

fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}

pub static NEWTONS_METHOD_FUNCTION: Op = Op::function(
    "newtons_method_function",
    "sympy.codegen.algorithms.newtons_method_function",
    &[
        pos("expr", Ty::Any),
        pos("wrt", Ty::Any),
        opt("params", Ty::Any, Lit::None),
        opt("func_name", Ty::Any, Lit::Str("newton")),
        opt("attrs", Ty::Any, Lit::Captured(HOME, "_default_attrs")),
        kwonly("delta", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    newtons_method_function,
)
.borrow_objects();

pub static NEWTONS_METHOD: Op = Op::function(
    "newtons_method",
    "sympy.codegen.algorithms.newtons_method",
    &[
        pos("expr", Ty::Any),
        pos("wrt", Ty::Any),
        opt("atol", Ty::Any, Lit::Float(1e-12)),
        opt("delta", Ty::Any, Lit::None),
        kwonly("rtol", Ty::Any, Lit::Float(4e-16)),
        kwonly("debug", Ty::Any, Lit::Bool(false)),
        kwonly("itermax", Ty::Any, Lit::None),
        kwonly("counter", Ty::Any, Lit::None),
        kwonly(
            "delta_fn",
            Ty::Any,
            Lit::Captured(HOME, "_default_delta_fn"),
        ),
        kwonly("cse", Ty::Any, Lit::Bool(false)),
        kwonly("handle_nan", Ty::Any, Lit::None),
        kwonly("bounds", Ty::Any, Lit::None),
    ],
    Ty::Any,
    newtons_method,
)
.borrow_objects();

fn newtons_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let wrt = a.value(1);
    let delta_expr = if let Some(callback) = a.given(8) {
        c.host
            .call_object(callback, vec![expr.clone(), wrt.clone()])?
    } else {
        // The source lambda's omitted default is evaluated in Rust. The
        // retained callable is metadata, and an explicitly supplied callback
        // still runs through the ordinary caller protocol.
        let negative = crate::raw_ops::negate(c, &expr)?;
        let derivative = attr::call(c, &expr, "diff", vec![wrt.clone()])?;
        crate::context::numeric_routing::divide(c, &negative, &derivative)?
    };
    let cses = if a.truthy(c, 9)? {
        let factored = attr::call(c, &delta_expr, "factor", vec![])?;
        let cse = base::global_value(c, "sympy.simplify.cse_main", "cse", Value::Builtin("cse"))?;
        let result = c
            .host
            .call_object(&cse, vec![Value::List(vec![factored])])?;
        let pair = super::fact_kb9::unpack(c, &result, 2)?;
        let mut replacements = vec![];
        for replacement in iter::items(c, &pair[0])? {
            let values = super::fact_kb9::unpack(c, &replacement, 2)?;
            replacements.push((c.convert(&values[0])?, c.convert(&values[1])?));
        }
        let reduced = super::fact_kb9::unpack(c, &pair[1], 1)?;
        Some((replacements, c.convert(&reduced[0])?))
    } else {
        None
    };
    let bounds = a.value(11);
    let bounds = if none(c, &bounds) {
        None
    } else {
        Some((
            c.sympify_expr(&slot::get_item(c, &bounds, &Value::int(0))?)?,
            c.sympify_expr(&slot::get_item(c, &bounds, &Value::int(1))?)?,
        ))
    };
    let opt_expr = |index| -> Result<Option<bela_core::Expr>> {
        let value = a.value(index);
        if none(c, &value) {
            Ok(None)
        } else {
            c.sympify_expr(&value).map(Some)
        }
    };
    let counter = a.value(7);
    let n = algorithms::Newton {
        atol: c.sympify_expr(&a.value(2))?,
        delta: opt_expr(3)?,
        rtol: c.sympify_expr(&a.value(4))?,
        debug: a.truthy(c, 5)?,
        itermax: opt_expr(6)?,
        counter: if c.truthy(&counter)? {
            Some(c.sympify_expr(&counter)?)
        } else {
            None
        },
        delta_expr: c.convert(&delta_expr)?,
        cse: cses,
        handle_nan: opt_expr(10)?,
        bounds,
    };
    let env = NativeEnv::new(c);
    env.finish(algorithms::newtons_method(
        c.core,
        &c.convert(&expr)?,
        &c.convert(&wrt)?,
        n,
        &env,
    ))
}

fn newtons_method_function(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let wrt = a.value(1);
    let params = if none(c, &a.value(2)) {
        Value::Tuple(vec![wrt.clone()])
    } else {
        a.value(2)
    };
    // Traverse before building the algorithm, as the source does. A caller's
    // one-shot parameter iterator is deliberately not cached/replayed.
    let mut pointers = vec![];
    for param in iter::items(c, &params)? {
        if let Some(node) = c.host.basic_expr(&param)?
            && codegen_class(&node) == Some(CodegenClass::Pointer)
        {
            let symbol = attr::get(c, &param, "symbol")?;
            let name = attr::get(c, &symbol, "name")?;
            let name = c.host.to_str(&name)?;
            let replacement = base::call_global(
                c,
                HOME,
                "Symbol",
                vec![Value::str(&format!("(*{name})"))],
                vec![],
                |c, args| Ok(Value::Expr(c.core.symbol(&c.host.to_str(&args[0])?))),
            )?;
            pointers.push((symbol, replacement));
        }
    }
    let mut delta = a.value(5);
    if none(c, &delta) {
        let name = attr::get(c, &wrt, "name")?;
        let name = crate::raw_ops::binary(c, crate::Arith::Add, &Value::str("d_"), &name)?;
        delta = base::call_global(c, HOME, "Symbol", vec![name], vec![], |c, args| {
            Ok(Value::Expr(c.core.symbol(&c.host.to_str(&args[0])?)))
        })?;
        if c.truthy(&attr::call(c, &expr, "has", vec![delta.clone()])?)? {
            delta = Value::None;
        }
    }
    let mut kwargs = vec![("delta".into(), delta)];
    kwargs.extend(a.varkw.iter().cloned());
    let native_kwargs = kwargs.clone();
    let algo = base::call_global(
        c,
        HOME,
        "newtons_method",
        vec![expr.clone(), wrt.clone()],
        kwargs,
        |c, args| NEWTONS_METHOD.run(c, &crate::bind(&NEWTONS_METHOD, args, native_kwargs)?),
    )?;
    let pointers = crate::object::copy::adopt_snapshot(c, Value::Dict(pointers))?;
    let algo = attr::call(c, &algo, "xreplace", vec![pointers])?;
    let params = iter::items(c, &params)?
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    let attrs = if a.given(4).is_none() {
        bela_codegen::Arg::Seq(vec![])
    } else {
        argument(c, &a.value(4))?
    };
    let env = NativeEnv::new(c);
    env.finish(algorithms::newtons_method_function(
        c.core,
        &c.convert(&expr)?,
        &c.convert(&wrt)?,
        params,
        &c.host.to_str(&a.value(3))?,
        attrs,
        c.convert(&algo)?,
        &env,
    ))
}

crate::register_ops! { NEWTONS_METHOD_FUNCTION, NEWTONS_METHOD, }
