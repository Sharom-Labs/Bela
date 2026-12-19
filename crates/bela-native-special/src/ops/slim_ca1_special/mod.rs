//! Special-function constructors and live HyperRep/beta callback protocols.
use super::slim_ca1_support::*;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_simplify::prelude::*;
use bela_special::prelude::*;

static HYPER_ATTRS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "hyper",
    attrs: &[
        ("ap", |c, value| {
            Ok(Value::Expr(require(c, value)?.args()[0].clone()))
        }),
        ("bq", |c, value| {
            Ok(Value::Expr(require(c, value)?.args()[1].clone()))
        }),
        ("argument", |c, value| {
            Ok(Value::Expr(require(c, value)?.args()[2].clone()))
        }),
    ],
};
crate::register_value_attrs! { HYPER_ATTRS }

fn property(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = require(c, &a.value(0))?;
    Ok(Value::Expr(bela_special::slim_ca1::hyper_property(
        &e,
        &c.string(&a.value(1), "name")?,
    )?))
}
fn hyperrep_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let args = exprs(c, &a.value(1))?;
    let Some(args) = bela_special::slim_ca1::hyperrep_eval(c.core, &args)? else {
        return Ok(Value::None);
    };
    call(c, &cls, args.into_iter().map(Value::Expr).collect())
}
fn hyperrep_rewrite(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let nonrep = c.host.truthy(&a.value(1))?;
    let e = require(c, &object)?;
    let (args, x, n, minus) = bela_special::slim_ca1::hyperrep_branch(c.core, e.args())?;
    let mut args: Vec<_> = args.into_iter().map(Value::Expr).collect();
    let cls = c.host.class_of(&object)?;
    let suffix = if minus { "_minus" } else { "" };
    let small = method(c, &cls, &format!("_expr_small{suffix}"), args.clone())?;
    if !nonrep {
        return Ok(small);
    }
    args.push(Value::Expr(n));
    let big = method(c, &cls, &format!("_expr_big{suffix}"), args)?;
    let (small, big) = (c.sympify_expr(&small)?, c.sympify_expr(&big)?);
    Ok(Value::Expr(c.core.hyperrep_nonrep(&x, &small, &big)?))
}
fn beta_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    let deep = a
        .varkw
        .iter()
        .find(|(k, _)| k == "deep")
        .map_or(Ok(true), |(_, v)| c.host.truthy(v))?;
    let args = get(c, &e, "args")?;
    let x = item(c, &args, 0)?;
    let y = if c.host.len_object(&args)? == 1 {
        x.clone()
    } else {
        item(c, &args, 1)?
    };
    let (x, y) = if deep {
        (
            c.host.call_method(&x, "doit", vec![], a.varkw.clone())?,
            c.host.call_method(&y, "doit", vec![], a.varkw.clone())?,
        )
    } else {
        (x, y)
    };
    Ok(Value::Expr(c.core.beta_doit(
        &require(c, &e)?,
        &require(c, &x)?,
        &require(c, &y)?,
    )?))
}
pub static PROPERTY: Op = Op::function(
    "slim_ca1_hyper_property",
    "sympy_bela._runtime.slim_ca1_hyper_property",
    &[pos("e", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    property,
);
pub static EVAL: Op = Op::function(
    "slim_ca1_hyperrep_eval",
    "sympy_bela._runtime.slim_ca1_hyperrep_eval",
    &[pos("cls", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    hyperrep_eval,
)
.borrow_objects();
pub static REWRITE: Op = Op::function(
    "slim_ca1_hyperrep_rewrite",
    "sympy_bela._runtime.slim_ca1_hyperrep_rewrite",
    &[pos("obj", Ty::Any), opt("nonrep", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    hyperrep_rewrite,
)
.borrow_objects();
pub static BETA: Op = Op::function(
    "slim_ca1_beta_doit",
    "sympy_bela._runtime.slim_ca1_beta_doit",
    &[pos("e", Ty::Any), varkw("hints")],
    Ty::Any,
    beta_doit,
)
.borrow_objects();
crate::register_ops! { PROPERTY, EVAL, REWRITE, BETA, HARMONIC, ADAPTER_HYPERREP_EVAL, }

fn harmonic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let target = c.string(&a.value(1), "target")?;
    let n = require(c, &a.value(2))?;
    let m = if c.host.same_object(&a.value(3), &Value::None) {
        c.core.integer(1)
    } else {
        require(c, &a.value(3))?
    };
    match target.as_str() {
        "Sum" => Ok(Value::Expr(c.detached(|| {
            bela_special::slim_ca1::harmonic_sum(c.core, &n, &m)
        })?)),
        "polygamma" => {
            let mv = Value::Expr(m.clone());
            if !(c.host.truthy(&get(c, &mv, "is_integer")?)?
                && c.host.truthy(&get(c, &mv, "is_positive")?)?)
            {
                return Ok(Value::None);
            }
            Ok(Value::Expr(bela_special::slim_ca1::harmonic_polygamma(
                c.core, &n, &m,
            )?))
        }
        "digamma" | "trigamma" => method(
            c,
            &object,
            "rewrite",
            vec![module(c, "sympy", "polygamma")?],
        ),
        "zeta" => Ok(Value::Expr(c.core.harmonic_as_zeta(&n, &m)?)),
        "tractable" => {
            let rewrite = |x: &Value| {
                c.host.call_method(
                    x,
                    "rewrite",
                    vec![Value::str("tractable")],
                    vec![("deep".into(), Value::Bool(true))],
                )
            };
            let pg = method(
                c,
                &object,
                "rewrite",
                vec![module(c, "sympy", "polygamma")?],
            )?;
            if !instance(c, &pg, "sympy", "harmonic")? {
                return rewrite(&pg);
            }
            let arg = Value::Expr(c.core.add([m.clone(), c.core.integer(-1)])?);
            if c.host.truthy(&get(c, &arg, "is_nonzero")?)? {
                return rewrite(&Value::Expr(bela_special::slim_ca1::zeta_difference(
                    c.core, &n, &m,
                )?));
            }
            Ok(Value::None)
        }
        _ => Err(
            bela_core::Error::InvalidArgument(format!("unknown rewrite target {target:?}")).into(),
        ),
    }
}
pub static HARMONIC: Op = Op::function(
    "slim_ca1_harmonic_rewrite",
    "sympy_bela._runtime.slim_ca1_harmonic_rewrite",
    &[
        pos("e", Ty::Any),
        pos("target", Ty::Str),
        pos("n", Ty::Any),
        opt("m", Ty::Any, Lit::None),
    ],
    Ty::Any,
    harmonic,
)
.borrow_objects();

// Legacy Python entry point: preserve metadata, reuse the original operation.
pub static ADAPTER_HYPERREP_EVAL: Op = {
    let mut op = Op::function_alias(&EVAL, "_adapter.ar2._hyperrep_eval", "sympy_bela._runtime.adapter.ar2._hyperrep_eval")
        .source_documentation(Some("`HyperRep.eval(*args)`: the arguments but the last unpolarified, `None`\nwhen that changes nothing."));
    op.bind_policy.diagnostic_name = Some("_hyperrep_eval");
    op
};
