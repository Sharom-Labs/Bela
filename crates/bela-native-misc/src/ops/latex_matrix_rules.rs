//! Matrix superscripts and logarithm grammar over class/field metadata.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::{Error, Func};
use bela_matrices::expressions as mx;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
fn at(v: &[Value], i: usize) -> Result<Value> {
    v.get(i)
        .cloned()
        .ok_or_else(|| Error::Index("list index out of range".into()).into())
}
fn matrix(ctx: &Ctx<'_>, receiver: &Value, v: &Value) -> Result<bool> {
    if ctx.host.has_attr(receiver, "_obj_is_sympy_Matrix") {
        let result =
            ctx.host
                .call_method(receiver, "_obj_is_sympy_Matrix", vec![v.clone()], vec![])?;
        return ctx.host.truthy(&result);
    }
    if ctx.host.has_attr(v, "is_Matrix") {
        return ctx.host.truthy(&ctx.host.get_attr(v, "is_Matrix")?);
    }
    Ok(match v {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
        Value::Expr(e) => mx::is_matrix(e),
        Value::Shared(s) => s
            .typed::<bela_core::matrix_data::MatrixStorage>()
            .is_some(),
        _ => ctx.host.is_explicit_matrix(v),
    })
}
fn kind(ctx: &Ctx<'_>, v: &Value) -> Result<Value> {
    if ctx.host.is_runtime_object(v, "lark.Token")? {
        ctx.host.get_attr(v, "type")
    } else {
        Ok(Value::None)
    }
}
fn is(ctx: &Ctx<'_>, v: &Value, text: &str) -> Result<bool> {
    if let Value::RuntimeObject(o) = v
        && o.class == "lark.Token"
    {
        return Ok(o.text.as_deref() == Some(text));
    }
    ctx.host.eq(v, &Value::str(text))
}
fn doit(ctx: &Ctx<'_>, base: &Value) -> Result<Value> {
    let explicit = match base {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
        Value::Shared(s) => s
            .typed::<bela_core::matrix_data::MatrixStorage>()
            .is_some(),
        _ => crate::matrix_support::is_matrix_base(ctx, base),
    };
    let op = if explicit {
        crate::find("MatrixBase.doit").expect("registered N17 operation")
    } else {
        crate::find("MatrixExpr.doit").expect("registered N17 operation")
    };
    let result = crate::matrix_support::call_method(ctx, op, base.clone(), vec![], vec![])?;
    match result {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let m = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            ctx.host.matrix_like(ctx.core, base, m.0.clone())
        }
        other => Ok(other),
    }
}
fn adjoint(ctx: &Ctx<'_>, e: &bela_core::Expr) -> Result<bela_core::Expr> {
    Ok(if bela_core::parameters::evaluate() {
        mx::doit::adjoint(e)?
    } else {
        ctx.core
            .func_unevaluated(Func::Adjoint, std::slice::from_ref(e))?
    })
}
fn explicit(ctx: &Ctx<'_>, base: &Value) -> bool {
    match base {
        Value::Shared(s) => s
            .typed::<bela_core::matrix_data::MatrixStorage>()
            .is_some(),
        _ => crate::matrix_support::is_matrix_base(ctx, base),
    }
}
fn rule(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = crate::context::readers::list(ctx, &a.value(1))?;
    if a.op.short_name() == "log" {
        let kind = kind(ctx, &at(&v, 0)?)?;
        let args = if ctx.host.eq(&kind, &Value::str("FUNC_LG"))? {
            vec![at(&v, 1)?, Value::int(10)]
        } else if ctx.host.eq(&kind, &Value::str("FUNC_LN"))? {
            vec![at(&v, 1)?]
        } else if ctx.host.eq(&kind, &Value::str("FUNC_LOG"))? {
            let mut underscore = false;
            for x in &v {
                if is(ctx, x, "_")? {
                    underscore = true;
                    break;
                }
            }
            if underscore {
                vec![at(&v, 3)?, at(&v, 2)?]
            } else {
                vec![at(&v, 1)?]
            }
        } else {
            return Ok(Value::None);
        };
        let args = args
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(if bela_core::parameters::evaluate() {
            ctx.core.func(Func::Log, &args)?
        } else {
            ctx.core.func_unevaluated(Func::Log, &args)?
        }));
    }
    let name = a.op.short_name();
    if matches!(name, "determinant" | "trace") {
        if name == "determinant" && !matches!(v.len(), 2 | 3) {
            return Ok(Value::None);
        }
        let base = if name == "determinant" && v.len() == 3 {
            if ctx.host.overrides(&a.value(0), "matrix") {
                ctx.host
                    .call_method(&a.value(0), "matrix", vec![a.value(1)], vec![])?
            } else {
                crate::matrix_support::run_op(
                    ctx,
                    &super::latex_transformer::MATRIX,
                    vec![a.value(0), a.value(1)],
                    vec![],
                )?
            }
        } else {
            let base = at(&v, 1)?;
            if !matrix(ctx, &a.value(0), &base)? {
                return Err(NativeError::LatexParsing(format!(
                    "Cannot take {name} of non-matrix."
                )));
            }
            base
        };
        if name == "trace" {
            return Ok(Value::Expr(mx::trace::new(
                ctx.core,
                &ctx.sympify_expr(&base)?,
            )?));
        }
        if name == "determinant" {
            let op = if explicit(ctx, &base) {
                crate::find("MatrixBase.det").expect("registered N17 operation")
            } else {
                crate::find("MatrixExpr.det").expect("registered N17 operation")
            };
            return crate::matrix_support::call_method(ctx, op, base, vec![], vec![]);
        }
        unreachable!("determinant/trace branches return")
    }
    let base = at(&v, 0)?;
    if a.op.short_name() == "matrix_prime" {
        let primes = ctx.host.get_attr(&at(&v, 1)?, "value")?;
        if !matrix(ctx, &a.value(0), &base)? {
            return Err(NativeError::LatexParsing(format!(
                "({}){} is not understood.",
                ctx.host.to_str(&base)?,
                ctx.host.to_str(&primes)?
            )));
        }
        return if ctx.host.sequence_len(&primes)? % 2 == 0 {
            Ok(base)
        } else {
            Ok(Value::Expr(mx::transpose::transpose(
                ctx.core,
                &ctx.sympify_expr(&base)?,
            )))
        };
    }
    let sup = match v.len() {
        3 => at(&v, 2)?,
        5 => at(&v, 3)?,
        _ => {
            return Err(Error::UnboundLocal(
                "cannot access local variable 'sup' where it is not associated with a value".into(),
            )
            .into());
        }
    };
    let is_matrix = matrix(ctx, &a.value(0), &base)?;
    if is_matrix {
        if ctx.host.eq(&sup, &Value::Expr(ctx.core.symbol("T")))? {
            return Ok(Value::Expr(mx::transpose::transpose(
                ctx.core,
                &ctx.sympify_expr(&base)?,
            )));
        }
        if ctx.host.eq(&sup, &Value::Expr(ctx.core.symbol("H")))? {
            return Ok(Value::Expr(adjoint(ctx, &ctx.sympify_expr(&base)?)?));
        }
    }
    let kind = kind(ctx, &sup)?;
    let mut mark = None;
    if !kind.is_none() {
        for (name, unit, adjoint) in [
            ("PRIMES", 1, false),
            ("PRIMES_VIA_CMD", 6, false),
            ("CMD_PRIME", 6, false),
            ("STARS", 1, true),
            ("STARS_VIA_CMD", 4, true),
            ("CMD_ASTERISK", 4, true),
        ] {
            if ctx.host.eq(&kind, &Value::str(name))? {
                mark = Some((unit, adjoint));
                break;
            }
        }
    }
    if is_matrix && let Some((unit, is_adjoint)) = mark {
        let count = ctx.host.sequence_len(&ctx.host.get_attr(&sup, "value")?)?;
        let even = (count as f64 / unit as f64) % 2.0 == 0.0;
        if even {
            return if is_adjoint {
                doit(ctx, &base)
            } else {
                Ok(base)
            };
        }
        let e = ctx.sympify_expr(&base)?;
        return Ok(Value::Expr(if is_adjoint {
            adjoint(ctx, &e)?
        } else {
            mx::transpose::transpose(ctx.core, &e)
        }));
    }
    if mark.is_some() {
        return Err(NativeError::LatexParsing(format!(
            "{} with superscript {} is not understood.",
            ctx.host.to_str(&base)?,
            ctx.host.to_str(&sup)?
        )));
    }
    let base = ctx.sympify_expr(&base)?;
    let exponent = ctx.sympify_expr(&sup)?;
    Ok(Value::Expr(if bela_core::parameters::evaluate() {
        ctx.core.pow(&base, &exponent)?
    } else {
        ctx.core.pow_unevaluated(&base, &exponent)?
    }))
}
macro_rules! rows {($($id:ident,$name:literal;)*)=>{$(pub static $id:Op=Op::method(concat!("TransformToSymPyExpr.",$name),concat!("sympy.parsing.latex.lark.transformer.TransformToSymPyExpr.",$name),"TransformToSymPyExpr",&[pos("self",Ty::Any),pos("tokens",Ty::Any)],Ty::Any,rule).borrow_objects();)*};}
rows! {MATRIX_PRIME,"matrix_prime";SUPERSCRIPT,"superscript";LOG,"log";DETERMINANT,"determinant";TRACE,"trace";}
