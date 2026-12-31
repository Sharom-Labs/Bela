//! Generalized bilinear transforms. Host services read fields/binding metadata.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_physics::control::ControlClass;
use bela_core::{Error, Expr, Integer, Node, Number};

fn rational(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let x = ctx.sympify_expr(v)?;
    let x = match x.as_number() {
        Some(Number::Float(f)) => {
            let r = f
                .to_big_rational()
                .ok_or_else(bela_core::number::too_large)?;
            ctx.core.rational(r.numer().clone(), r.denom().clone())?
        }
        Some(Number::Integer(_) | Number::Rational(_)) => x,
        _ => return Err(Error::Type(format!("invalid input: {x}")).into()),
    };
    Ok(ctx
        .core
        .rational_limit_denominator(&x, &Integer::from(1000i64))?)
}
fn transform(ctx: &Ctx<'_>, tf: &Value, period: &Value, alpha: &Value) -> Result<Value> {
    let (num, den, var) = if let Value::Expr(e) = tf {
        let (Some(kind), Node::Compound(_, a)) =
            (bela_physics::control::ControlClass::of_expr(e), e.node())
        else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_SISO'",
                ctx.host.type_name(tf)
            ))
            .into());
        };
        match kind {
            ControlClass::TransferFunction | ControlClass::PIDController => {
                (a[0].clone(), a[1].clone(), a[2].clone())
            }
            ControlClass::Series | ControlClass::Parallel | ControlClass::Feedback => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'num'",
                    kind.name()
                ))
                .into());
            }
            _ => return Err(Error::Unsupported("Not implemented for MIMO systems.".into()).into()),
        }
    } else {
        if !ctx.host.truthy(&ctx.host.get_attr(tf, "is_SISO")?)? {
            return Err(Error::Unsupported("Not implemented for MIMO systems.".into()).into());
        }
        let var = ctx.basic(&ctx.host.get_attr(tf, "var")?)?;
        let num = ctx.basic(&ctx.host.get_attr(tf, "num")?)?;
        let den = ctx.basic(&ctx.host.get_attr(tf, "den")?)?;
        (num, den, var)
    };
    let alpha = rational(ctx, alpha)?;
    let period = ctx.sympify_expr(period)?;
    let (n, d) = ctx.core.control_gbt(&num, &den, &var, &period, &alpha)?;
    let list = |xs: Vec<Expr>| Value::List(xs.into_iter().map(Value::Expr).collect());
    Ok(Value::Tuple(vec![list(n), list(d)]))
}
fn run(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.op.name == "gbt" {
        return transform(ctx, &a.value(0), &a.value(1), &a.value(2));
    }
    let alpha = match a.op.name {
        "forward_diff" => ctx.core.zero(),
        "backward_diff" => ctx.core.one(),
        "bilinear" => ctx.core.rational(1, 2)?,
        _ => unreachable!(),
    };
    let alpha = Value::Expr(alpha);
    let current = ctx
        .host
        .module_operation("sympy.physics.control.lti", "gbt")?;
    if !ctx.host.is_builtin(&current, "gbt") {
        return ctx.host.call(&current, vec![a.value(0), a.value(1), alpha]);
    }
    transform(ctx, &a.value(0), &a.value(1), &alpha)
}
pub static GBT: Op = Op::function(
    "gbt",
    "sympy.physics.control.lti.gbt",
    &[
        pos("tf", Ty::Any),
        pos("sample_per", Ty::Any),
        pos("alpha", Ty::Any),
    ],
    Ty::Any,
    run,
)
.borrow_objects();
macro_rules! diff {
    ($id:ident,$name:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.physics.control.lti.", $name),
            &[pos("tf", Ty::Any), pos("sample_per", Ty::Any)],
            Ty::Any,
            run,
        )
        .borrow_objects();
    };
}
diff!(BILINEAR, "bilinear");
diff!(FORWARD_DIFF, "forward_diff");
diff!(BACKWARD_DIFF, "backward_diff");
