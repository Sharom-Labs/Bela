//! Polynomial construction policy and retained option/exception protocols.
use crate::object::{attr, base, slot};
use crate::op::{Ty, pos, varargs, varkw};
use crate::ops::slim_po1::slim_po1_options::{build_value, items, none, option_get};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;
use bela_polytools::prelude::*;

fn polys(c: &Ctx<'_>, name: &str) -> Result<Value> {
    base::global_value(c, "sympy.polys", name, Value::Class(name.into()))
}
fn option(c: &Ctx<'_>, opt: &Value, name: &str) -> Result<Value> {
    if c.host.exports_containers() {
        attr::get(c, opt, name)
    } else {
        option_get(c, opt, name)
    }
}
fn options(c: &Ctx<'_>, gens: Value, args: Value) -> Result<Value> {
    base::call_global(
        c,
        "sympy.polys.polyoptions",
        "build_options",
        vec![gens, args],
        vec![],
        |c, a| build_value(c, a[0].clone(), a[1].clone()),
    )
}
pub fn poly_opts(c: &Ctx<'_>, opt: &Value) -> Result<PolyOpts> {
    let strings = |name| -> Result<Vec<String>> {
        let v = option(c, opt, name)?;
        if none(c, &v) {
            Ok(vec![])
        } else {
            items(c, &v)?.iter().map(|v| c.string(v, name)).collect()
        }
    };
    let tristate = |name| -> Result<Option<bool>> {
        let v = option(c, opt, name)?;
        if none(c, &v) {
            Ok(None)
        } else {
            c.host.truthy(&v).map(Some)
        }
    };
    let gens = items(c, &option(c, opt, "gens")?)?
        .iter()
        .map(|v| c.basic(v))
        .collect::<Result<Vec<_>>>()?;
    let d = option(c, opt, "domain")?;
    Ok(PolyOpts {
        gens,
        domain: if none(c, &d) {
            None
        } else {
            Some(crate::ops::slim_po1::slim_po1_conversion::domain(c, &d)?)
        },
        field: c.host.truthy(&option(c, opt, "field")?)?,
        composite: tristate("composite")?,
        extension: c
            .host
            .same_object(&option(c, opt, "extension")?, &Value::Bool(true)),
        greedy: tristate("greedy")?,
        expand: !c
            .host
            .same_object(&option(c, opt, "expand")?, &Value::Bool(false)),
        sort: strings("sort")?,
        wrt: strings("wrt")?,
        fraction: true,
    })
}
// The old Python call sites accept the opaque PyPoly storage. Reading _rep
// here is mechanical projection of a value result, never a frontend math call.
fn record(c: &Ctx<'_>, p: Poly) -> Result<Value> {
    c.host.own_polynomial_record(p)
}
fn new_poly(c: &Ctx<'_>, cls: &Value, p: Poly) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call(c, cls, "_new", vec![record(c, p)?])
    } else {
        Ok(Value::poly(p, false))
    }
}
fn set_options(c: &Ctx<'_>, opt: &Value, p: &Value, polys: bool) -> Result<()> {
    slot::set_item(c, opt, Value::str("gens"), attr::get(c, p, "gens")?)?;
    slot::set_item(c, opt, Value::str("domain"), attr::get(c, p, "domain")?)?;
    set_polys(c, opt, polys)
}
fn set_polys(c: &Ctx<'_>, opt: &Value, polys: bool) -> Result<()> {
    if none(c, &option(c, opt, "polys")?) {
        slot::set_item(c, opt, Value::str("polys"), Value::Bool(polys))?;
    }
    Ok(())
}
fn failed(c: &Ctx<'_>, opt: &Value, origs: &[Value], exprs: &[Value], seq: bool) -> NativeError {
    let (args, message) = if !seq && origs.len() == 1 && exprs.len() == 1 {
        (
            vec![opt.clone(), origs[0].clone(), exprs[0].clone()],
            if c.host.exports_containers() {
                Ok(String::new())
            } else {
                c.host
                    .to_str(&origs[0])
                    .map(|s| format!("Cannot construct a polynomial from {s}"))
            },
        )
    } else {
        (
            vec![
                opt.clone(),
                Value::List(origs.to_vec()),
                Value::List(exprs.to_vec()),
                Value::Bool(true),
            ],
            if c.host.exports_containers() {
                Ok(String::new())
            } else {
                origs
                    .iter()
                    .map(|v| c.host.to_str(v))
                    .collect::<Result<Vec<_>>>()
                    .map(|v| format!("Cannot construct polynomials from {}", v.join(", ")))
            },
        )
    };
    // Formatting remains deferred in the runtime exception; C needs its text.
    NativeError::Raised {
        module: "sympy_bela._sympy_bela.polys.polyerrors",
        class: "PolificationFailed",
        args,
        message: message.unwrap_or_default(),
    }
}
fn from_expr(c: &Ctx<'_>, expr: &Value, opt: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let p = poly_opts(c, opt)?;
        if let Some((poly, _)) = c.poly_of(expr)? {
            let poly =
                c.detached(|| bela_polytools::options::construct::from_poly(c.core, &poly, &p))?;
            let value = Value::poly(poly, false);
            set_options(c, opt, &value, true)?;
            return Ok(value);
        }
        let e = c.sympify_expr(expr)?;
        return match c.detached(|| c.core.poly_from_expr_api(&e, &p))? {
            Some(poly) => {
                let value = Value::poly(poly, false);
                set_options(c, opt, &value, false)?;
                Ok(value)
            }
            None => {
                let once = if p.expand {
                    Value::Expr(c.core.expand(&e)?)
                } else {
                    Value::Expr(e)
                };
                Err(failed(c, opt, std::slice::from_ref(expr), &[once], false))
            }
        };
    }
    let cls = polys(c, "Poly")?;
    let e = base::call_global(
        c,
        "sympy.core",
        "sympify",
        vec![expr.clone()],
        vec![],
        |c, a| c.host.sympify(c.core, &a[0]),
    )?;
    if c.host.instance_of(&e, &cls)? {
        let p = attr::call(c, &cls, "_from_poly", vec![e, opt.clone()])?;
        set_options(c, opt, &p, true)?;
        return Ok(p);
    }
    let basic = base::global_value(c, "sympy.core", "Basic", Value::Class("Basic".into()))?;
    if !c.host.instance_of(&e, &basic)? {
        return Err(failed(c, opt, std::slice::from_ref(expr), &[e], false));
    }
    let x = c.basic(&e)?;
    let opts = poly_opts(c, opt)?;
    match c.detached(|| c.core.poly_from_expr_api(&x, &opts))? {
        Some(p) => {
            let p = new_poly(c, &cls, p)?;
            set_options(c, opt, &p, false)?;
            Ok(p)
        }
        None => {
            let once = if opts.expand {
                attr::call(c, &e, "expand", vec![])?
            } else {
                e
            };
            Err(failed(c, opt, std::slice::from_ref(expr), &[once], false))
        }
    }
}
fn parallel(c: &Ctx<'_>, exprs: &[Value], opt: &Value) -> Result<Vec<Value>> {
    let cls = polys(c, "Poly")?;
    if c.host.exports_containers()
        && exprs.len() == 2
        && c.host.instance_of(&exprs[0], &cls)?
        && c.host.instance_of(&exprs[1], &cls)?
    {
        let f = attr::call(c, &cls, "_from_poly", vec![exprs[0].clone(), opt.clone()])?;
        let g = attr::call(c, &cls, "_from_poly", vec![exprs[1].clone(), opt.clone()])?;
        let fg = attr::call(c, &f, "unify", vec![g])?;
        let f = slot::get_item(c, &fg, &Value::int(0))?;
        let g = slot::get_item(c, &fg, &Value::int(1))?;
        slot::set_item(c, opt, Value::str("gens"), attr::get(c, &f, "gens")?)?;
        slot::set_item(c, opt, Value::str("domain"), attr::get(c, &f, "domain")?)?;
        set_polys(c, opt, true)?;
        return Ok(vec![f, g]);
    }
    let runtime = c.host.exports_containers();
    if !runtime && exprs.len() == 2 {
        if let (Some((f, _)), Some((g, _))) = (c.poly_of(&exprs[0])?, c.poly_of(&exprs[1])?) {
            let opts = poly_opts(c, opt)?;
            let (f, g) = c.detached(|| -> bela_core::Result<_> {
                let f = bela_polytools::options::construct::from_poly(c.core, &f, &opts)?;
                let g = bela_polytools::options::construct::from_poly(c.core, &g, &opts)?;
                c.core.poly_unify(&f, &g)
            })?;
            let values = vec![Value::poly(f, false), Value::poly(g, false)];
            set_options(c, opt, &values[0], true)?;
            return Ok(values);
        }
    }
    let sympify = if runtime {
        Some(base::global_value(
            c,
            "sympy.core",
            "sympify",
            Value::Builtin("sympify"),
        )?)
    } else {
        None
    };
    let basic = if runtime {
        Some(base::global_value(
            c,
            "sympy.core",
            "Basic",
            Value::Class("Basic".into()),
        )?)
    } else {
        None
    };
    let mut sympified = vec![];
    let mut is_poly = vec![];
    let mut bad = false;
    for e in exprs {
        let s = match &sympify {
            Some(f) => base::construct(c, f, vec![e.clone()], vec![])?,
            None => {
                if c.poly_of(e)?.is_some() {
                    e.clone()
                } else {
                    c.host.sympify(c.core, e)?
                }
            }
        };
        let p = if runtime {
            c.host.instance_of(&s, &cls)?
        } else {
            c.poly_of(&s)?.is_some()
        };
        if !p {
            bad |= match &basic {
                Some(b) => !c.host.instance_of(&s, b)?,
                None => !matches!(s, Value::Expr(_)),
            };
        }
        is_poly.push(p);
        sympified.push(s);
    }
    if bad {
        return Err(failed(c, opt, exprs, &sympified, true));
    }
    let mut es = vec![];
    for (s, p) in sympified.iter().zip(&is_poly) {
        if *p {
            if c.host.exports_containers() {
                es.push(c.basic(&attr::call(c, s, "as_expr", vec![])?)?);
            } else {
                let (p, _) = c.poly_of(s)?.unwrap();
                es.push(c.core.poly_as_expr(&p));
            }
        } else {
            es.push(c.basic(s)?);
        }
    }
    let opts = poly_opts(c, opt)?;
    match c.detached(|| c.core.parallel_poly_from_expr_mixed(&es, &is_poly, &opts))? {
        Ok(ps) => {
            let out = ps
                .into_iter()
                .map(|p| new_poly(c, &cls, p))
                .collect::<Result<Vec<_>>>()?;
            if let Some(f) = out.first() {
                slot::set_item(c, opt, Value::str("gens"), attr::get(c, f, "gens")?)?;
                slot::set_item(c, opt, Value::str("domain"), attr::get(c, f, "domain")?)?;
            }
            set_polys(c, opt, is_poly.iter().any(|p| *p))?;
            Ok(out)
        }
        Err(once) => Err(failed(
            c,
            opt,
            exprs,
            &once.into_iter().map(Value::Expr).collect::<Vec<_>>(),
            true,
        )),
    }
}
fn allowed(c: &Ctx<'_>, args: Value, flags: Value) -> Result<()> {
    base::call_global(
        c,
        "sympy.polys.polyoptions",
        "allowed_flags",
        vec![args, flags],
        vec![],
        |c, args| {
            let op = &crate::ops::slim_po1::slim_po1_options::ALLOWED_FLAGS;
            op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
        },
    )?;
    Ok(())
}
fn from_expr_args(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flags = items(c, &a.value(3))?
        .iter()
        .map(|v| c.string(v, "flags").map(|s| Value::str(&s)))
        .collect::<Result<Vec<_>>>()?;
    allowed(c, a.value(2), Value::List(flags))?;
    let opt = options(c, a.value(1), a.value(2))?;
    let opts = poly_opts(c, &opt)?;
    let e = c.basic(&a.value(0))?;
    match c.detached(|| e.context().poly_from_expr_api(&e, &opts))? {
        Some(p) => record(c, p),
        None => Ok(Value::None),
    }
}
fn polify_args(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let exprs = items(c, &a.value(1))?;
    let args = if c.host.exports_containers() {
        base::call_on_class(
            c,
            base::Base::Named("builtins", "dict"),
            "copy",
            vec![a.value(3)],
            vec![],
        )?
    } else {
        a.value(3)
    };
    let flags = Value::List(
        items(c, &a.value(4))?
            .iter()
            .map(|v| c.string(v, "allowed").map(|s| Value::str(&s)))
            .collect::<Result<_>>()?,
    );
    allowed(c, args.clone(), flags)?;
    let opt = options(c, a.value(2), args)?;
    // Legacy build() decodes once before entering the conversion helper.
    let _ = poly_opts(c, &opt)?;
    let result = if exprs.len() == 1 {
        from_expr(c, &exprs[0], &opt).map(|p| vec![p])
    } else {
        parallel(c, &exprs, &opt)
    };
    match result {
        Ok(ps) => Ok(Value::Tuple(vec![
            Value::List(ps),
            Value::Bool(c.host.truthy(&option(c, &opt, "polys")?)?),
        ])),
        Err(error) => {
            let class = base::global_value(
                c,
                "sympy_bela._sympy_bela.polys.polyerrors",
                "PolificationFailed",
                Value::Class("PolificationFailed".into()),
            )?;
            let known = matches!(
                &error,
                NativeError::Raised {
                    module: "sympy_bela._sympy_bela.polys.polyerrors",
                    class: "PolificationFailed",
                    ..
                }
            ) || (matches!(&error, NativeError::Core(Error::Polynomial(_)))
                && crate::exception_class(&error) == Some("PolificationFailed"));
            if !known && !c.host.exception_matches(&error, &class)? {
                return Err(error);
            }
            let message = if c.host.exports_containers() {
                String::new()
            } else {
                let expressions = match &error {
                    NativeError::Raised { args, .. } if args.len() >= 3 => {
                        if args.len() == 4 {
                            items(c, &args[2])?
                        } else {
                            vec![args[2].clone()]
                        }
                    }
                    _ => exprs.clone(),
                };
                format!(
                    "{name}({}) failed without generators",
                    expressions
                        .iter()
                        .map(|e| c.host.to_str(e))
                        .collect::<Result<Vec<_>>>()?
                        .join(", ")
                )
            };
            let args = if c.host.exports_containers() {
                vec![
                    Value::str(&name),
                    Value::int(exprs.len() as i64),
                    c.host.error_value(error)?,
                ]
            } else {
                vec![]
            };
            Err(NativeError::Raised {
                module: "sympy.polys",
                class: "ComputationFailed",
                args,
                message,
            })
        }
    }
}
pub static FROM_EXPR_ARGS: Op = Op::function(
    "_poly_from_expr_args",
    "sympy_bela._runtime._po1_poly_from_expr_args",
    &[
        pos("f", Ty::Any),
        pos("gens", Ty::Any),
        pos("args", Ty::Any),
        pos("flags", Ty::Any),
    ],
    Ty::Any,
    from_expr_args,
)
.borrow_objects();
pub static FROM_EXPR: Op = Op::function(
    "poly_from_expr",
    "sympy.polys.polytools.poly_from_expr",
    &[
        pos("expr", Ty::Any),
        varargs("gens", Ty::Any),
        varkw("args"),
    ],
    Ty::Any,
    |c, a| {
        let opt = options(
            c,
            Value::Tuple(a.varargs.clone()),
            Value::Dict(
                a.varkw
                    .iter()
                    .map(|(k, v)| (Value::str(k), v.clone()))
                    .collect(),
            ),
        )?;
        let _ = poly_opts(c, &opt)?;
        Ok(Value::Tuple(vec![from_expr(c, &a.value(0), &opt)?, opt]))
    },
)
.borrow_objects();
pub static PARALLEL: Op = Op::function(
    "_parallel_poly_from_expr",
    "sympy_bela._runtime._po1_parallel_poly_from_expr",
    &[pos("exprs", Ty::Any), pos("opt", Ty::Any)],
    Ty::Any,
    |c, a| {
        let opt = a.value(1);
        Ok(Value::Tuple(vec![
            Value::List(parallel(c, &items(c, &a.value(0))?, &opt)?),
            opt,
        ]))
    },
)
.borrow_objects();
pub static POLIFY_ARGS: Op = Op::function(
    "_polify_args",
    "sympy_bela._runtime._po1_polify_args",
    &[
        pos("name", Ty::Str),
        pos("exprs", Ty::Any),
        pos("gens", Ty::Any),
        pos("args", Ty::Any),
        pos("allowed", Ty::Any),
    ],
    Ty::Any,
    polify_args,
)
.borrow_objects();
crate::register_ops! {FROM_EXPR_ARGS,FROM_EXPR,PARALLEL,POLIFY_ARGS, AR4_PARALLEL_POLY_FROM_EXPR, }

// Preserve the legacy binding metadata; the kernel and protocol flags are shared.
pub static AR4_PARALLEL_POLY_FROM_EXPR: Op = {
    let mut op = Op::function_alias(
        &PARALLEL,
        "_adapter.ar4._parallel_poly_from_expr",
        "sympy_bela._runtime.adapter.ar4._parallel_poly_from_expr",
    )
    .source_documentation(Some(
        "`_parallel_poly_from_expr(exprs, opt)`: the polys and `opt`.",
    ));
    op.bind_policy.diagnostic_name = Some("_parallel_poly_from_expr");
    op
};
