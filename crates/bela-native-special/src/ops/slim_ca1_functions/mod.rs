//! Elementary and special constructor policies over generic object protocols.
use super::slim_ca1_support::*;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Arith, Ctx, NativeError, Result, Value, raw_ops};
use bela_core::{Compound, Error, Expr, Func, Node, Special};
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

fn none(c: &Ctx<'_>, v: &Value) -> bool {
    c.host.same_object(v, &Value::None)
}
fn unevaluated(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    Ok(if !none(c, value) {
        instance(c, value, "builtins", "bool")? && !c.host.truthy(value)?
    } else {
        !bela_core::parameters::evaluate()
    })
}
fn name(c: &Ctx<'_>, cls: &Value) -> Result<String> {
    c.string(&get(c, cls, "__name__")?, "name")
}
fn raw(c: &Ctx<'_>, name: &str, args: Vec<Expr>) -> Result<Value> {
    Ok(Value::Expr(if name == "ExprCondPair" {
        c.core.expr_cond_pair_new(&args[0], &args[1])?
    } else {
        let f = Func::from_name(name)
            .ok_or_else(|| Error::InvalidArgument(format!("unknown function {name:?}")))?;
        c.core.func_unevaluated(f, &args)?
    }))
}
fn defined(c: &Ctx<'_>, cls: &Value, args: Vec<Value>, evaluate: Value) -> Result<Value> {
    if matches!(cls, Value::Foreign(_)) {
        let f = module(c, "sympy._sympy_bela.core.function", "defined_new")?;
        let mut all = vec![cls.clone()];
        all.extend(args);
        return c
            .host
            .call_object_kw(&f, all, vec![("evaluate".into(), evaluate)]);
    }
    let f = c
        .host
        .function_reference(cls)?
        .ok_or_else(|| Error::Type("expected a function class".into()))?;
    let args = args
        .iter()
        .map(|x| c.sympify_expr(x))
        .collect::<Result<Vec<_>>>()?;
    if unevaluated(c, &evaluate)? {
        if let bela_core::raw::FunctionRef::Builtin(f) = &f {
            return Ok(Value::Expr(c.core.func_unevaluated(*f, &args)?));
        }
    }
    Ok(Value::Expr(f.apply(c.core, &args)?))
}
fn matrix_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let args = c.host.tuple_items(&a.value(1))?;
    let evaluate = a.value(2);
    if args.len() == 1 && !unevaluated(c, &evaluate)? {
        if get(c, &args[0], "is_Matrix").is_ok_and(|v| c.host.truthy(&v).unwrap_or(false)) {
            let native = if !c.host.exports_containers() {
                match c.host.function_reference(&cls)? {
                    Some(bela_core::raw::FunctionRef::Builtin(
                        f @ (Func::Transpose | Func::Adjoint),
                    )) => Some(f.name()),
                    _ => None,
                }
            } else {
                None
            };
            let name = match native {
                Some(name) => name.to_owned(),
                None => c.string(&get(c, &cls, "_matrix_method")?, "method")?,
            };
            return method(c, &args[0], &name, vec![]);
        }
    }
    defined(c, &cls, args, evaluate)
}
fn minmax(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = c
        .host
        .tuple_items(&a.value(1))?
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let name = name(c, &a.value(0))?;
    if unevaluated(c, &a.value(2))? {
        return raw(c, &name, args);
    }
    let f = Func::from_name(&name)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown function {name:?}")))?;
    Ok(Value::Expr(c.core.func(f, &args)?))
}
fn sign_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let mut kw = a.varkw.clone();
    let deep = if none(c, &a.value(1)) {
        Value::Bool(true)
    } else {
        a.value(1)
    };
    kw.push(("deep".into(), deep));
    let s = if c.host.exports_containers() {
        let doit = get(c, &module(c, "sympy.core.basic", "Basic")?, "doit")?;
        c.host.call_object_kw(&doit, vec![e.clone()], kw)?
    } else {
        invoke_kw(c, "Basic.doit", vec![e.clone()], kw)?
    };
    if c.host.eq(&s, &e)? {
        let x = item(c, &get(c, &e, "args")?, 0)?;
        if c.host
            .same_object(&get(c, &x, "is_zero")?, &Value::Bool(false))
        {
            let abs = Value::Expr(c.core.func(Func::Abs, &[require(c, &x)?])?);
            return raw_ops::true_divide(c, &x, &abs);
        }
    }
    Ok(s)
}
fn round_cmp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = if a.truthy(c, 3)? {
        Value::Expr(c.strict_sympify(&a.value(1))?)
    } else {
        c.sympify(&a.value(1))?
    };
    let op = c.string(&a.value(2), "op")?;
    let k = match op.as_str() {
        "<" => Compound::StrictLessThan,
        "<=" => Compound::LessThan,
        ">" => Compound::StrictGreaterThan,
        ">=" => Compound::GreaterThan,
        _ => return Err(Error::InvalidArgument(format!("unknown operator {op:?}")).into()),
    };
    let (r, py_bool) = c
        .core
        .round_compare(k, &require(c, &a.value(0))?, &require(c, &other)?)?;
    if py_bool {
        Ok(Value::Bool(c.host.truthy(&Value::Expr(r))?))
    } else {
        Ok(Value::Expr(r))
    }
}
fn exp_instance(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(1);
    let exp = module(c, "sympy.functions.elementary.exponential", "exp")?;
    if c.host.exports_containers() {
        let cls = c.host.class_of(&object)?;
        for k in items(c, &get(c, &cls, "__mro__")?)? {
            if c.host.same_object(&k, &exp) {
                return Ok(Value::Bool(true));
            }
        }
    } else if instance(c, &object, "sympy.functions.elementary.exponential", "exp")? {
        return Ok(Value::Bool(true));
    }
    if !instance(c, &object, "sympy.core.power", "Pow")? {
        return Ok(Value::Bool(false));
    }
    Ok(Value::Bool(
        matches!(require(c,&object)?.node(),Node::Pow([b,_]) if matches!(b.node(),Node::Special(Special::E))),
    ))
}
fn log_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (cls, arg, base, evaluate) = (a.value(0), a.value(1), a.value(2), a.value(3));
    if none(c, &base) {
        return defined(c, &cls, vec![arg], evaluate);
    }
    let (arg, base) = (c.sympify(&arg)?, c.sympify(&base)?);
    let name = name(c, &cls)?;
    if unevaluated(c, &evaluate)? {
        return raw(c, &name, vec![require(c, &arg)?, require(c, &base)?]);
    }
    if c.host.eq(&base, &Value::int(1))? {
        return c
            .host
            .module_value("sympy.core.singleton", "S", Value::Builtin("S"))
            .and_then(|s| {
                get(
                    c,
                    &s,
                    if c.host.eq(&arg, &Value::int(1))? {
                        "NaN"
                    } else {
                        "ComplexInfinity"
                    },
                )
            });
    }
    let log = |x: &Value| call(c, &cls, vec![x.clone()]);
    let quotient = || raw_ops::true_divide(c, &log(&arg)?, &log(&base)?);
    let multiplicity = c.host.module_value(
        "sympy._sympy_bela.core.intfunc",
        "_multiplicity",
        Value::Builtin("_multiplicity"),
    )?;
    match call(c, &multiplicity, vec![base.clone(), arg.clone()]) {
        Ok(n) => {
            if c.host.truthy(&n)? {
                let power = match c.host.binary_operator("**", &base, &n)? {
                    Some(v) => v,
                    None => Value::Expr(c.core.pow(&require(c, &base)?, &require(c, &n)?)?),
                };
                let rest = raw_ops::true_divide(c, &arg, &power)?;
                let fraction = raw_ops::true_divide(c, &log(&rest)?, &log(&base)?)?;
                return raw_ops::binary(c, Arith::Add, &n, &fraction);
            }
            quotient()
        }
        Err(e)
            if c.host
                .exception_matches(&e, &module(c, "builtins", "ValueError")?)? =>
        {
            let exp1 = get(c, &module(c, "sympy.core.singleton", "S")?, "Exp1")?;
            if !c.host.same_object(&base, &exp1) {
                quotient()
            } else {
                log(&arg)
            }
        }
        Err(e) => Err(e),
    }
}
fn func_name(c: &Ctx<'_>, object: &Value) -> Result<String> {
    let f = get(c, object, "func").unwrap_or_else(|_| object.clone());
    let name = match get(c, &f, "__name__") {
        Ok(n) => c.string(&n, "name")?,
        Err(_) => c.host.type_name(object),
    };
    Ok(name.rsplit('.').next().unwrap_or_default().to_owned())
}
fn expr_cond(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = c.sympify(&a.value(1))?;
    let mut cond = a.value(2);
    let s = || module(c, "sympy.core.singleton", "S");
    if c.host.eq(&cond, &Value::Bool(true))? {
        cond = get(c, &s()?, "true")?;
    } else if c.host.eq(&cond, &Value::Bool(false))? {
        cond = get(c, &s()?, "false")?;
    } else if instance(c, &cond, "sympy.core.basic", "Basic")?
        && c.host.truthy(&method(
            c,
            &cond,
            "has",
            vec![module(
                c,
                "sympy.functions.elementary.piecewise",
                "Piecewise",
            )?],
        )?)?
    {
        cond = Value::Expr(c.core.expr_cond(&require(c, &cond)?)?);
    }
    if !(instance(c, &cond, "sympy.logic.boolalg", "Boolean")?
        || instance(c, &cond, "sympy.core.symbol", "Symbol")?)
    {
        return Err(Error::Type(format!(
            "\nSecond argument must be a Boolean, not `{}`",
            func_name(c, &cond)?
        ))
        .into());
    }
    raw(
        c,
        "ExprCondPair",
        vec![require(c, &expr)?, require(c, &cond)?],
    )
}
fn piecewise(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = c.host.tuple_items(&a.value(1))?;
    if args.is_empty() {
        return Err(Error::Type("At least one (expr, cond) pair expected.".into()).into());
    }
    let ecp = module(c, "sympy.functions.elementary.piecewise", "ExprCondPair")?;
    let s = module(c, "sympy.core.singleton", "S")?;
    let (t, f) = (get(c, &s, "true")?, get(c, &s, "false")?);
    let mut pairs = vec![];
    let mut last_true = false;
    for ec in args {
        let xs = get(c, &ec, "args").unwrap_or(ec);
        let pair = call(c, &ecp, items(c, &xs)?)?;
        let cond = item(c, &get(c, &pair, "args")?, 1)?;
        if c.host.same_object(&cond, &f) {
            continue;
        }
        pairs.push(require(c, &pair)?);
        if c.host.same_object(&cond, &t) {
            last_true = true;
            break;
        }
    }
    let options = a.value(2);
    let value = if none(c, &options) {
        Value::None
    } else {
        match crate::object::slot::get_item(c, &options, &Value::str("evaluate")) {
            Ok(v) => v,
            Err(e) if c.host.is_key_error(&e) => Value::None,
            Err(e) => return Err(e),
        }
    };
    let evaluate = if none(c, &value) {
        bela_core::parameters::evaluate()
    } else {
        c.host.truthy(&value)?
    };
    if evaluate {
        return Ok(Value::Expr(c.core.func(Func::Piecewise, &pairs)?));
    }
    if pairs.len() == 1 && last_true {
        return Ok(Value::Expr(pairs[0].args()[0].clone()));
    }
    raw(c, "Piecewise", pairs)
}
fn intervals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pwe = require(c, &a.value(0))?;
    let sym = c.sympify_expr(&a.value(1))?;
    let err = a.truthy(c, 2)?;
    let pairs: Vec<_> = pwe
        .args()
        .iter()
        .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
        .collect();
    Ok(
        match c.detached(|| c.core.piecewise_intervals_msg(&pairs, &sym, err))? {
            Ok(xs) => Value::Tuple(vec![
                Value::Bool(true),
                Value::List(
                    xs.into_iter()
                        .map(|(a, b, e, i)| {
                            Value::Tuple(vec![
                                Value::Expr(a),
                                Value::Expr(b),
                                Value::Expr(e),
                                Value::int_u64(i as u64),
                            ])
                        })
                        .collect(),
                ),
            ]),
            Err(msg) => Value::Tuple(vec![
                Value::Bool(false),
                msg.map_or(Value::Bool(false), |s| Value::str(&s)),
            ]),
        },
    )
}
macro_rules! constructor {
    ($id:ident,$name:literal,[$($p:literal),*],$run:expr) => {
        pub static $id: Op = Op::function(concat!("slim_ca1_",$name),concat!("sympy_bela._runtime.slim_ca1_",$name),&[$(pos($p,Ty::Any)),*],Ty::Any,$run).borrow_objects();
    };
}
constructor!(
    MATRIX,
    "matrix_aware_new",
    ["cls", "args", "evaluate"],
    matrix_new
);
constructor!(MINMAX, "minmax_new", ["cls", "args", "evaluate"], minmax);
pub static SIGN: Op = Op::function(
    "slim_ca1_sign_doit",
    "sympy_bela._runtime.slim_ca1_sign_doit",
    &[pos("e", Ty::Any), pos("deep", Ty::Any), varkw("hints")],
    Ty::Any,
    sign_doit,
)
.borrow_objects();
constructor!(
    ROUND,
    "round_cmp",
    ["e", "other", "op", "strict"],
    round_cmp
);
constructor!(EXP, "exp_instancecheck", ["cls", "instance"], exp_instance);
constructor!(LOG, "log_new", ["cls", "arg", "base", "evaluate"], log_new);
constructor!(
    ECP,
    "expr_cond_pair_new",
    ["cls", "expr", "cond"],
    expr_cond
);
constructor!(PW, "piecewise_new", ["cls", "args", "options"], piecewise);
constructor!(
    INTERVALS,
    "piecewise_intervals",
    ["pw", "sym", "err_on_eq"],
    intervals
);
pub static ARGSET: Op = Op::function(
    "slim_ca1_argset",
    "sympy_bela._runtime.slim_ca1_argset",
    &[pos("e", Ty::Any)],
    Ty::Any,
    |c, a| {
        // Runtime frozenset consumes the iterator, preserving its hash/equality hooks.
        let members = items(c, &get(c, &a.value(0), "args")?)?;
        if !c.host.exports_containers() {
            return Ok(Value::FrozenSet(members));
        }
        let members = list(c, members)?;
        call(c, &module(c, "builtins", "frozenset")?, vec![members])
    },
)
.borrow_objects();
fn defined_options(c: &Ctx<'_>, cls: &Value, args: Vec<Value>, options: &Value) -> Result<Value> {
    let mut evaluate = Value::None;
    if !none(c, options) {
        let iterator = c.host.iterator(options)?;
        while let Some(k) = c.host.next_item(&iterator)? {
            let v = crate::object::slot::get_item(c, options, &k)?;
            if c.string(&k, "keyword")? == "evaluate" {
                evaluate = v;
            } else {
                return Err(Error::Type(format!(
                    "defined_new() got an unexpected keyword argument '{}'",
                    c.host.to_str(&k)?
                ))
                .into());
            }
        }
    }
    defined(c, cls, args, evaluate)
}
fn heaviside(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (cls, arg, h0) = (a.value(0), a.value(1), a.value(2));
    let h0 = if !none(c, &h0)
        && !(c.host.instance_of(&h0, &cls)? && c.host.len_object(&get(c, &h0, "args")?)? == 1)
    {
        h0
    } else {
        get(c, &module(c, "sympy.core.singleton", "S")?, "Half")?
    };
    defined_options(c, &cls, vec![arg, h0], &a.value(3))
}
fn pargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = get(c, &a.value(0), "args")?;
    if c.host.same_object(
        &item(c, &args, 1)?,
        &get(c, &module(c, "sympy.core.singleton", "S")?, "Half")?,
    ) {
        let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(0),
            stop: Value::int(1),
            step: Value::int(1),
            original: None,
        }));
        return crate::object::slot::get_item(c, &args, &slice);
    }
    Ok(args)
}
fn poly_binary(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && (match &(right) {
            Value::Payload(__n16_payload_0)
                if bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        })
    {
        if op == "/" {
            let expression = invoke(c, "Poly.as_expr", vec![right.clone()])?;
            return raw_ops::true_divide(c, left, &expression);
        }
        return if match &(left) {
            Value::Payload(__n16_payload_0)
                if bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        } {
            invoke(c, "Poly.mul", vec![left.clone(), right.clone()])
        } else {
            invoke(c, "Poly.mul", vec![right.clone(), left.clone()])
        };
    }
    if let Some(value) = c.host.binary_operator(op, left, right)? {
        return Ok(value);
    }
    if op == "/" {
        raw_ops::true_divide(c, left, right)
    } else {
        raw_ops::binary(c, Arith::Mul, left, right)
    }
}
fn pochhammer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (cls, x, k) = (a.value(0), a.value(1), a.value(2));
    let rising = c.host.subclass_of(
        &cls,
        &module(
            c,
            "sympy.functions.combinatorial.factorials",
            "RisingFactorial",
        )?,
    )?;
    if get(c, &x, "is_Poly").is_ok_and(|v| c.host.truthy(&v).unwrap_or(false)) {
        let k = c.sympify(&k)?;
        if c.host.truthy(&get(c, &k, "is_Integer")?)? {
            if c.host.truthy(&get(c, &k, "is_zero")?)? {
                return get(c, &module(c, "sympy.core.singleton", "S")?, "One");
            }
            let negative = c.host.truthy(&get(c, &k, "is_negative")?)?;
            let name = if rising || negative { "rf" } else { "ff" };
            if c.host.len_object(&get(c, &x, "gens")?)? != 1 {
                return Err(Error::InvalidArgument(format!(
                    "{name} only defined for polynomials on one generator"
                ))
                .into());
            }
            let integer = if c.host.exports_containers() {
                method(c, &k, "__int__", vec![])?
            } else {
                Value::Int(c.host.int(&k)?)
            };
            let kk = c.index(&integer, "k")?;
            let mut r = Value::int(1);
            if kk > 0 {
                for i in 0..kk {
                    let shifted = method(
                        c,
                        &x,
                        "shift",
                        vec![Value::int(if rising { i } else { -i })],
                    )?;
                    r = poly_binary(c, "*", &r, &shifted)?;
                }
                return Ok(r);
            }
            for i in 1..=kk.abs() {
                let shifted = method(
                    c,
                    &x,
                    "shift",
                    vec![Value::int(if rising { -i } else { i })],
                )?;
                r = poly_binary(c, "*", &r, &shifted)?;
            }
            return poly_binary(c, "/", &Value::int(1), &r);
        }
    }
    defined_options(c, &cls, vec![x, k], &a.value(3))
}
fn optional_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = vec![a.value(1)];
    if !none(c, &a.value(2)) {
        args.push(a.value(2));
    }
    defined_options(c, &a.value(0), args, &a.value(3))
}
fn index_fdiff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let argindex = a.value(1);
    let index_args = if c.host.exports_containers() {
        get(c, &c.host.class_of(&e)?, "_index_args")?
    } else {
        Value::Tuple(
            bela_special::slim_ca1::index_args(&require(c, &e)?)
                .iter()
                .copied()
                .map(Value::int)
                .collect(),
        )
    };
    let n = c.host.len_object(&get(c, &e, "args")?)?;
    let i = c.index(&argindex, "argindex")?;
    if crate::object::slot::contains(c, &index_args, &argindex)? || i < 1 || i as usize > n {
        // Runtime adapters build the real exception with retained args. Do not
        // eagerly stringify user objects in a Python exception constructor.
        let message = if c.host.exports_containers() {
            String::new()
        } else {
            format!(
                "Invalid operation with argument number {} for Function {}",
                c.host.to_str(&argindex)?,
                c.host.to_str(&e)?
            )
        };
        return Err(NativeError::Raised {
            module: "sympy.core.function",
            class: "ArgumentIndexError",
            args: vec![e, argindex],
            message,
        });
    }
    let e = require(c, &e)?;
    Ok(Value::Expr(
        e.context().function_fdiff(&e, (i - 1) as usize)?,
    ))
}
constructor!(
    HEAVISIDE,
    "heaviside_new",
    ["cls", "arg", "H0", "options"],
    heaviside
);
constructor!(PARGS, "heaviside_pargs", ["e"], pargs);
constructor!(
    POCHHAMMER,
    "pochhammer_new",
    ["cls", "x", "k", "options"],
    pochhammer
);
constructor!(
    OPTIONAL,
    "optional_new",
    ["cls", "a", "b", "options"],
    optional_new
);
constructor!(INDEX, "index_fdiff", ["e", "argindex"], index_fdiff);
crate::register_ops! { MATRIX,MINMAX,SIGN,ROUND,EXP,LOG,ECP,PW,INTERVALS,ARGSET,HEAVISIDE,PARGS,POCHHAMMER,OPTIONAL,INDEX, ADAPTER_EXPR_COND_PAIR_NEW, ADAPTER_EXP_INSTANCECHECK, ADAPTER_PIECEWISE_INTERVALS, ADAPTER_SIGN_DOIT, ADAPTER_INDEX_FDIFF, }

// Legacy Python entry point: preserve metadata, reuse the original operation.
pub static ADAPTER_EXPR_COND_PAIR_NEW: Op = {
    let mut op = Op::function_alias(&ECP, "_adapter.ar2.expr_cond_pair_new", "sympy_bela._runtime.adapter.ar2.expr_cond_pair_new")
        .source_documentation(Some("`ExprCondPair(expr, cond)` (other keywords, as unpickling passes\n`evaluate`, are ignored)."));
    op.params = &[
        pos("_cls", Ty::Any),
        pos("expr", Ty::Any),
        pos("cond", Ty::Any),
        varkw("_kwargs"),
    ];
    op.shape = crate::op::Shape {
        npos: 3,
        var_pos: None,
        var_kw: Some(3),
    };
    op.bind_policy.diagnostic_name = Some("expr_cond_pair_new");
    op
};

// Legacy Python entry point: preserve metadata, reuse the original operation.
pub static ADAPTER_EXP_INSTANCECHECK: Op = {
    let mut op = Op::function_alias(
        &EXP,
        "_adapter.ar2.exp_instancecheck",
        "sympy_bela._runtime.adapter.ar2.exp_instancecheck",
    )
    .source_documentation(Some(
        "`isinstance(x, exp)`: an `exp`, or a power of `E` (as with\n`exp_is_pow`).",
    ));
    op.bind_policy.diagnostic_name = Some("exp_instancecheck");
    op
};

// Legacy Python entry point: preserve metadata, reuse the original operation.
pub static ADAPTER_PIECEWISE_INTERVALS: Op = {
    let mut op = Op::function_alias(&INTERVALS, "_adapter.ar2.piecewise_intervals", "sympy_bela._runtime.adapter.ar2.piecewise_intervals")
        .source_documentation(Some("`Piecewise._intervals(sym, err_on_Eq)`: `(True, [(a, b, expr, i),\n...])`, the intervals in which each expression applies, or `(False,\nmessage)` (`(False, False)` without one)."));
    op.params = &[
        pos("pw", Ty::Any),
        pos("sym", Ty::Any),
        opt("err_on_eq", Ty::Any, Lit::None),
    ];
    op.bind_policy.diagnostic_name = Some("piecewise_intervals");
    op
};

// Legacy Python entry point: preserve metadata, reuse the original operation.
pub static ADAPTER_SIGN_DOIT: Op = {
    let mut op = Op::function_alias(
        &SIGN,
        "_adapter.ar2.sign_doit",
        "sympy_bela._runtime.adapter.ar2.sign_doit",
    )
    .source_documentation(Some(
        "`sign(x).doit()`: `x/Abs(x)` for a nonzero `x` the sign doesn't\nevaluate for.",
    ));
    op.params = &[
        pos("e", Ty::Any),
        opt("deep", Ty::Any, Lit::None),
        varkw("hints"),
    ];
    op.bind_policy.diagnostic_name = Some("sign_doit");
    op
};

// Legacy Python entry point: preserve metadata, reuse the original operation.
pub static ADAPTER_INDEX_FDIFF: Op = {
    let mut op = Op::function_alias(&INDEX, "_adapter.ar2.index_fdiff", "sympy_bela._runtime.adapter.ar2.index_fdiff")
        .source_documentation(Some("`fdiff` of a function some of whose arguments (`_index_args`, from 1)\ncan't be differentiated: `ArgumentIndexError` for those."));
    op.bind_policy.diagnostic_name = Some("index_fdiff");
    op
};
