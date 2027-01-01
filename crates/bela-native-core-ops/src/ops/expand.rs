//! `expand(e, deep=True, modulus=None, ..., **hints)`, `Expr.expand` and
//! the `expand_<hint>` shorthands (`sympy.core.function`).
//!
//! `**hints` is an option bag: SymPy's standard hints are named
//! parameters, the optional ones (`complex`, `func`, `trig`, `force`,
//! `factor`, `frac`/`numer`/`denom` with `exact`, `diracdelta` with `wrt`,
//! the quantum `commutator` and `tensorproduct`) are read from the bag by
//! truth, and any other hint is ignored, as SymPy ignores a hint no class
//! implements (an expression with host-defined classes raises
//! `NotImplementedError`: their `_eval_expand_<hint>` cannot run natively).
use bela_core::{Error, Expr, Hints};

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varkw};
use crate::value::Value;

const fn hint(name: &'static str) -> Param {
    opt(name, Ty::Truthy, Lit::Bool(true))
}

const EXPAND_TAIL: [Param; 9] = [
    hint("deep"),
    opt("modulus", Ty::Expr, Lit::None),
    hint("power_base"),
    hint("power_exp"),
    hint("mul"),
    hint("log"),
    hint("multinomial"),
    hint("basic"),
    varkw("hints"),
];

const fn with_first(first: Param) -> [Param; 10] {
    let t = EXPAND_TAIL;
    [first, t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8]]
}

static EXPAND_PARAMS: [Param; 10] = with_first(pos("e", Ty::Expr));
static EXPR_EXPAND_PARAMS: [Param; 10] = with_first(pos("self", Ty::Expr));

pub static EXPAND: Op = Op::function(
    "expand",
    "sympy.core.function.expand",
    &EXPAND_PARAMS,
    Ty::Expr,
    expand,
);

pub static EXPR_EXPAND: Op = Op::method(
    "Expr.expand",
    "sympy.core.expr.Expr.expand",
    "Expr",
    &EXPR_EXPAND_PARAMS,
    Ty::Expr,
    expand,
);

pub static RELATIONAL_EXPAND: Op = Op::method(
    "Relational.expand",
    "sympy.core.relational.Relational.expand",
    "Relational",
    &[pos("self", Ty::Basic), varkw("kwargs")],
    Ty::Any,
    relational_expand,
);

pub static SEQFORMULA_EXPAND: Op = Op::method(
    "SeqFormula.expand",
    "sympy.series.sequences.SeqFormula.expand",
    "SeqFormula",
    &[
        pos("self", Ty::Basic),
        crate::op::varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    seqformula_expand,
);

/// `Relational.expand(**kwargs)`: `self.func(*(arg.expand(**kwargs) for
/// arg in self.args))`.
fn relational_expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rel = a.value(0);
    let kw: Vec<(&str, Value)> = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let args = ctx
        .convert(&rel)?
        .args()
        .iter()
        .map(|x| {
            crate::bind::call_method(
                ctx,
                &EXPR_EXPAND,
                Value::Expr(x.clone()),
                vec![],
                kw.clone(),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    ctx.host.rebuild(ctx.core, &rel, args)
}

/// `SeqFormula.expand(*args, **kwargs)`: `SeqFormula(expand(self.formula,
/// *args, **kwargs), self.args[1])`.
fn seqformula_expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seq = a.value(0);
    let e = ctx.convert(&seq)?;
    let [formula, limits] = e.args() else {
        return Err(NativeError::Core(Error::InvalidArgument(
            "not a SeqFormula".into(),
        )));
    };
    let mut pos_args = vec![Value::Expr(formula.clone())];
    pos_args.extend(a.varargs.iter().cloned());
    let kw: Vec<(&str, Value)> = a
        .varkw
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let f = crate::bind::run_op(ctx, &EXPAND, pos_args, kw)?;
    ctx.host
        .rebuild(ctx.core, &seq, vec![f, Value::Expr(limits.clone())])
}

const DEEP: [Param; 2] = [pos("expr", Ty::Expr), hint("deep")];

pub static EXPAND_MUL: Op = Op::function(
    "expand_mul",
    "sympy.core.function.expand_mul",
    &DEEP,
    Ty::Expr,
    |c, a| shorthand(c, a, "mul", None),
);
pub static EXPAND_TRIG: Op = Op::function(
    "expand_trig",
    "sympy.core.function.expand_trig",
    &DEEP,
    Ty::Expr,
    |c, a| shorthand(c, a, "trig", None),
);
pub static EXPAND_MULTINOMIAL: Op = Op::function(
    "expand_multinomial",
    "sympy.core.function.expand_multinomial",
    &DEEP,
    Ty::Expr,
    |c, a| shorthand(c, a, "multinomial", None),
);
pub static EXPAND_COMPLEX: Op = Op::function(
    "expand_complex",
    "sympy.core.function.expand_complex",
    &DEEP,
    Ty::Expr,
    |c, a| shorthand(c, a, "complex", None),
);
pub static EXPAND_POWER_EXP: Op = Op::function(
    "expand_power_exp",
    "sympy.core.function.expand_power_exp",
    &DEEP,
    Ty::Expr,
    |c, a| shorthand(c, a, "power_exp", None),
);
pub static EXPAND_POWER_BASE: Op = Op::function(
    "expand_power_base",
    "sympy.core.function.expand_power_base",
    &[
        pos("expr", Ty::Expr),
        hint("deep"),
        opt("force", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    |c, a| shorthand(c, a, "power_base", Some(("force", a.value(2)))),
);
pub static EXPAND_FUNC: Op = Op::function(
    "expand_func",
    "sympy.core.function.expand_func",
    &DEEP,
    Ty::Expr,
    expand_func,
);
pub static EXPAND_LOG: Op = Op::function(
    "expand_log",
    "sympy.core.function.expand_log",
    &[
        pos("expr", Ty::Expr),
        hint("deep"),
        opt("force", Ty::Truthy, Lit::Bool(false)),
        opt("factor", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Expr,
    expand_log,
);

/// The standard hints as given (the objects, read by truth when needed).
#[derive(Clone)]
struct Standard {
    deep: Value,
    flags: [Value; 6],
}

/// The option bag, consumed as SymPy's `hints.pop(name, False)` does.
#[derive(Clone)]
struct Bag(Vec<(String, Value)>);

impl Bag {
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    fn take(&mut self, name: &str) -> Option<Value> {
        let i = self.0.iter().position(|(k, _)| k == name)?;
        Some(self.0.remove(i).1)
    }

    fn pop(&mut self, ctx: &Ctx<'_>, name: &str) -> Result<bool> {
        match self.take(name) {
            Some(v) => ctx.truthy(&v),
            None => Ok(false),
        }
    }
}

fn expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let std = Standard {
        deep: a.value(1),
        flags: [
            a.value(3),
            a.value(4),
            a.value(5),
            a.value(6),
            a.value(7),
            a.value(8),
        ],
    };
    expand_with(ctx, &a.value(0), &std, &a.value(2), Bag(a.varkw.clone()))
}

fn expand_with(
    ctx: &Ctx<'_>,
    e: &Value,
    std: &Standard,
    modulus: &Value,
    mut hints: Bag,
) -> Result<Value> {
    let h = ctx.host;
    let e = ctx.sympify(e)?;
    // `sympify(e).expand` is read first: data without an `expand` method
    // fails this attribute lookup, not the conversions below.
    let method = h.get_method(&e, "expand")?;
    if crate::owner::boolean_host(h, "matrix.call.is_explicit_matrix", &e) {
        // By name, as SymPy does: a matrix expression takes its hints only so.
        let names = [
            "power_base",
            "power_exp",
            "mul",
            "log",
            "multinomial",
            "basic",
        ];
        let mut named = vec![
            ("deep".into(), std.deep.clone()),
            ("modulus".into(), modulus.clone()),
        ];
        for (name, flag) in names.into_iter().zip(&std.flags) {
            named.push((name.into(), flag.clone()));
        }
        named.extend(hints.0);
        return h.call_kw(&method, vec![], named);
    }
    let exact = match hints.get("exact") {
        Some(v) => ctx.truthy(v)?,
        None => false,
    };
    let fraction = |e: &Value| -> Result<(Value, Value)> {
        let (n, d) = ctx.core.fraction_pub(&ctx.convert(e)?, exact);
        Ok((Value::Expr(n), Value::Expr(d)))
    };
    if hints.pop(ctx, "frac")? {
        let (n, d) = fraction(&e)?;
        let n = expand_with(ctx, &n, std, modulus, hints.clone())?;
        let d = expand_with(ctx, &d, std, modulus, hints)?;
        return h.div(ctx.core, &n, &d);
    }
    if hints.pop(ctx, "denom")? {
        let (n, d) = fraction(&e)?;
        let d = expand_with(ctx, &d, std, modulus, hints)?;
        return h.div(ctx.core, &n, &d);
    }
    if hints.pop(ctx, "numer")? {
        let (n, d) = fraction(&e)?;
        let n = expand_with(ctx, &n, std, modulus, hints)?;
        return h.div(ctx.core, &n, &d);
    }
    if !modulus.is_none() {
        return expand_modulus(ctx, &e, std, modulus, hints);
    }
    let mut complex = hints.pop(ctx, "complex")?;
    let trig = hints.pop(ctx, "trig")?;
    let force = hints.pop(ctx, "force")?;
    let factor = hints.pop(ctx, "factor")?;
    let deep = ctx.truthy(&std.deep)?;
    let mut f = [false; 6];
    for (o, v) in f.iter_mut().zip(&std.flags) {
        *o = ctx.truthy(v)?;
    }
    let [power_base, power_exp, mul, log, multinomial, basic] = f;
    let diracdelta = hints.pop(ctx, "diracdelta")?;
    // `wrt` is the variable of the `diracdelta` hint (alone it does nothing).
    let wrt = hints.take("wrt");
    let func = hints.pop(ctx, "func")?;
    hints.pop(ctx, "exact")?;
    let commutator = hints.pop(ctx, "commutator")?;
    let tensorproduct = hints.pop(ctx, "tensorproduct")?;
    let c = ctx.core;
    let mut e = e;
    // Hints run in sorted order: complex, diracdelta, func, then the others.
    if (diracdelta || func) && complex {
        let x = ctx.convert(&e)?;
        let only_complex = Hints {
            deep,
            power_base: false,
            power_exp: false,
            mul: false,
            log: false,
            multinomial: false,
            basic: false,
            complex: true,
            trig: false,
            force: false,
            factor: false,
        };
        e = Value::Expr(ctx.detached(|| c.expand_hints(&x, &only_complex))?);
        complex = false;
    }
    if diracdelta {
        let x = ctx.convert(&e)?;
        let wrt = match wrt.filter(|w| !w.is_none()) {
            Some(w) => Some(ctx.sympify_expr(&w)?),
            None => None,
        };
        e = Value::Expr(c.expand_diracdelta_hint(&x, wrt.as_ref(), deep)?);
    }
    if func {
        let x = ctx.convert(&e)?;
        e = Value::Expr(ctx.detached(|| c.expand_func(&x, deep))?);
    }
    // Any other hint names an `_eval_expand_<hint>` method: no engine class
    // has one, so SymPy ignores it; a host-defined class might define it,
    // which the engine cannot run.
    for (k, v) in &hints.0 {
        if ctx.truthy(v)? && ctx.convert(&e)?.has_opaque() {
            return Err(NativeError::Core(Error::NotImplemented(format!(
                "expand with {k}={}",
                h.repr(v)?
            ))));
        }
    }
    let hints = Hints {
        deep,
        power_base,
        power_exp,
        mul,
        log,
        multinomial,
        basic,
        complex,
        trig,
        force,
        factor,
    };
    let x = ctx.convert(&e)?;
    if commutator || tensorproduct {
        use crate::runtime_services::{QUANTUM_EXPAND, QuantumExpand};
        if let Some(expand) = crate::registry::service::<QuantumExpand>(QUANTUM_EXPAND) {
            return Ok(Value::Expr(expand(
                c,
                &x,
                &hints,
                commutator,
                tensorproduct,
            )?));
        }
        // Quantum classes are opaque. A partial native registry can still
        // ignore these hints for ordinary expressions, but cannot safely
        // decide which opaque classes implement them without the owner.
        if x.has_opaque() {
            return Err(
                Error::Unsupported("quantum expansion owner is not installed".into()).into(),
            );
        }
    }
    let standard = deep && power_base && power_exp && mul && log && multinomial && basic;
    let r: Expr = if standard && !complex && !trig && !force && !factor {
        ctx.detached(|| c.expand(&x))?
    } else {
        ctx.detached(|| c.expand_hints(&x, &hints))?
    };
    Ok(Value::Expr(r))
}

/// `expand(e, modulus=m)`: the expansion with each term's rational
/// coefficient reduced modulo `m`.
fn expand_modulus(
    ctx: &Ctx<'_>,
    e: &Value,
    std: &Standard,
    modulus: &Value,
    hints: Bag,
) -> Result<Value> {
    let h = ctx.host;
    let m = ctx.sympify_expr(modulus)?;
    let positive_integer = matches!(
        m.as_number(),
        Some(bela_core::Number::Integer(i)) if !i.is_zero() && !i.is_negative()
    );
    if !positive_integer {
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "modulus must be a positive integer, got {}",
            h.to_str(&Value::Expr(m.clone()))?
        ))));
    }
    let expr = expand_with(ctx, e, std, &Value::None, hints)?;
    let x = ctx.convert(&expr)?;
    let terms = if bela_core::order::class_name(&x) == "Add" {
        x.args().to_vec()
    } else {
        vec![x]
    };
    let m = Value::Expr(m);
    let mut out = vec![];
    for term in terms {
        let (coeff, tail) = h.as_coeff_mul(ctx.core, &Value::Expr(term), true)?;
        let coeff = h.rem(ctx.core, &coeff, &m)?;
        if ctx.truthy(&coeff)? {
            out.push(h.mul(ctx.core, &coeff, &tail)?);
        }
    }
    h.add(ctx.core, out)
}

/// `expand_<hint>(expr, deep=True)`: `sympify(expr).expand(deep=deep,
/// <hint>=True)` with the other standard hints off.
fn shorthand(
    ctx: &Ctx<'_>,
    a: &Args,
    on: &'static str,
    extra: Option<(&'static str, Value)>,
) -> Result<Value> {
    let mut kw: Vec<(String, Value)> = vec![("deep".into(), a.value(1))];
    for h in [
        "basic",
        "log",
        "mul",
        "power_exp",
        "power_base",
        "multinomial",
    ] {
        kw.push((h.into(), Value::Bool(h == on)));
    }
    if !kw.iter().any(|(k, _)| k == on) {
        kw.push((on.into(), Value::Bool(true)));
    }
    if let Some((k, v)) = extra {
        kw.push((k.into(), v));
    }
    let e = ctx.sympify(&a.value(0))?;
    if !matches!(e, Value::Expr(_)) || ctx.host.overrides(&e, "expand") {
        return ctx.host.call_method(&e, "expand", vec![], kw);
    }
    let args = bind(&EXPR_EXPAND, vec![e], kw)?;
    expand(ctx, &args)
}

/// `expand_func(expr, deep=True)`: only the `func` hint.
fn expand_func(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let deep = a.truthy(ctx, 1)?;
    let e = a.expr(ctx, 0)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.expand_func(&e, deep))?))
}

/// `expand_log(expr, deep=True, force=False, factor=False)`.
fn expand_log(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (deep, force, factor) = (a.truthy(ctx, 1)?, a.truthy(ctx, 2)?, a.truthy(ctx, 3)?);
    let e = a.expr(ctx, 0)?;
    let c = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| c.expand_log_full(&e, deep, force, factor))?,
    ))
}

bela_native_base::independent_call!(
    EXPAND_MANY,
    "expand_many",
    EXPAND,
    Some(8),
    expand_request,
    "expand",
    ">>> from sympy_bela import expand_many\n\
     >>> from sympy_bela.sympy import symbols\n\
     >>> x, y = symbols(\"x y\")\n\
     >>> expand_many([(x + 1)**2, x*(x + y)])\n\
     [x**2 + 2*x + 1, x**2 + x*y]\n"
);
crate::register_ops! { EXPAND_MANY }

fn expand_request(ctx: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    let Some(v @ Value::Expr(e)) = a.given(0) else {
        return false;
    };
    a.varkw.is_empty()
        && a.given(2).is_none_or(Value::is_none)
        && (1..=8)
            .filter(|i| *i != 2)
            .all(|i| a.given(i).is_none_or(|v| matches!(v, Value::Bool(_))))
        && scalar_tree(e, &[])
        && !ctx.host.overrides(v, "expand")
}
