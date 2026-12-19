//! SV1 host-sensitive Lambda arguments and fancy-set dispatch.
use crate::object::iter;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::{Compound, Error, Expr, Node};
use bela_sets::prelude::FancysetsComplexRegionContext as _;
use bela_sets::prelude::SetexprContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

fn parameter_argument(
    c: &Ctx<'_>,
    params: &[Expr],
    args: &[Value],
    body: &Expr,
) -> Result<Option<Value>> {
    if params.len() != args.len() {
        return Ok(None);
    }
    for (parameter, argument) in params.iter().zip(args) {
        if parameter == body {
            return Ok(Some(argument.clone()));
        }
        if matches!(parameter.node(), Node::Compound(Compound::Tuple, _)) {
            // This is the old Lambda probe, NOT iterable()'s _iterable
            // override: exclude str/dict, then actually call iter(arg).
            if matches!(argument, Value::Str(_) | Value::Dict(_))
                || crate::object::dict::of(argument).is_some()
            {
                continue;
            }
            if matches!(argument, Value::Foreign(_)) {
                let class = c.host.class_of(argument)?;
                let string = c
                    .host
                    .module_value("builtins", "str", Value::Builtin("str"))?;
                let dict = c
                    .host
                    .module_value("builtins", "dict", Value::Builtin("dict"))?;
                if c.host.subclass_of(&class, &string)? || c.host.subclass_of(&class, &dict)? {
                    continue;
                }
            }
            match iter::of(c, argument) {
                Ok(_) => {}
                Err(error) if c.host.is_type_error(&error) => continue,
                Err(error) => return Err(error),
            }
            // Probe and collection are separate on purpose: user __iter__
            // is called twice, exactly as in the former Python adapter.
            let items = iter::items(c, argument)?;
            if let Some(value) = parameter_argument(c, parameter.args(), &items, body)? {
                return Ok(Some(value));
            }
        }
    }
    Ok(None)
}
pub static SV1_LAMBDA_CALL: Op = Op::function(
    "slim_sv1_lambda_call",
    "sympy_bela._runtime.slim_sv1_lambda_call",
    &[pos("l", Ty::Basic), pos("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let lambda = a.expr(c, 0)?;
        let raw = iter::items(c, &a.value(1))?;
        let (signature, body) = c.core.lambda_parts(&lambda)?;
        if let Some(value) = parameter_argument(c, signature.args(), &raw, &body)? {
            return Ok(value);
        }
        let args = raw
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(
            c.detached(|| c.core.lambda_call(&lambda, &args))?,
        ))
    },
);
pub static SV1_IMAGESET_OP: Op = Op::function(
    "slim_sv1_imageset_op",
    "sympy_bela._runtime.slim_sv1_imageset_op",
    &[pos("op", Ty::Str), pos("s", Ty::Basic)],
    Ty::Expr,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let s = a.expr(c, 1)?;
        Ok(Value::Expr(match op.as_str() {
            "base_set" => c.detached(|| c.core.imageset_base_set(&s))?,
            "doit" => c.detached(|| c.core.imageset_doit(&s))?,
            _ => {
                return Err(
                    Error::InvalidArgument(format!("unknown ImageSet operation {op}")).into(),
                );
            }
        }))
    },
);
pub static SV1_COMPLEX_REGION_OP: Op = Op::function(
    "slim_sv1_complex_region_op",
    "sympy_bela._runtime.slim_sv1_complex_region_op",
    &[pos("op", Ty::Str), pos("s", Ty::Basic)],
    Ty::Expr,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let s = a.expr(c, 1)?;
        Ok(Value::Expr(match op.as_str() {
            "sets" => c.core.complex_region_sets(&s)?,
            "a_interval" => c.detached(|| c.core.complex_region_interval(&s, 0))?,
            "b_interval" => c.detached(|| c.core.complex_region_interval(&s, 1))?,
            "expr" => c.core.complex_region_expr(&s)?,
            "from_real" => c.detached(|| c.core.complex_region_from_real(&s))?,
            _ => {
                return Err(
                    Error::InvalidArgument(format!("unknown ComplexRegion operation {op}")).into(),
                );
            }
        }))
    },
);
pub static SV1_SETEXPR_EVAL_FUNC: Op = Op::function(
    "slim_sv1_setexpr_eval_func",
    "sympy_bela._runtime.slim_sv1_setexpr_eval_func",
    &[pos("se", Ty::Basic), pos("f", Ty::Any)],
    Ty::Expr,
    |c, a| {
        let se = a.expr(c, 0)?;
        if let Some(name) = c.string_value(&a.value(1)) {
            let function = bela_core::Func::from_name(&name)
                .ok_or_else(|| Error::InvalidArgument(format!("unknown function {name}")))?;
            return Ok(Value::Expr(
                c.detached(|| c.core.setexpr_eval_class(&se, function))?,
            ));
        }
        let lambda = c.convert(&a.value(1))?;
        Ok(Value::Expr(
            c.detached(|| c.core.setexpr_eval_lambda(&se, &lambda))?,
        ))
    },
);
crate::register_ops! { SV1_LAMBDA_CALL, SV1_IMAGESET_OP, SV1_COMPLEX_REGION_OP, SV1_SETEXPR_EVAL_FUNC }
