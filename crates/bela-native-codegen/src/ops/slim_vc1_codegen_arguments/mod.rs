//! Codegen argument classification and legacy Env traversal policy.
use super::slim_vc1_geometry::ArgumentCodec;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Ctx, Result, SympifyOptions, Value};
use bela_codegen::CodegenClass;
use bela_codegen::{Arg, CgResult, Env};
use bela_core::{Error, Expr};

fn builtin(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    c.host.instance_of(
        value,
        &base::global_value(c, "builtins", name, Value::Class(name.into()))?,
    )
}
fn sequence(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<Arg> {
    let iterator = codec.iterator(c, value)?;
    let mut args = Vec::new();
    while let Some(value) = codec.next(&iterator)? {
        args.push(argument_with(c, &value, codec)?);
    }
    Ok(Arg::Seq(args))
}
pub fn argument_with(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<Arg> {
    if value.is_none() || c.host.same_object(value, &Value::None) {
        return Ok(Arg::None);
    }
    if codec.expression_object(value) {
        return Ok(Arg::Expr(c.convert(value)?));
    }
    if builtin(c, value, "bool")? {
        return Ok(Arg::Bool(c.host.truthy(value)?));
    }
    if let Some(text) = codec.strict_text(value)? {
        return Ok(Arg::Str(text));
    }
    if let Some(expression) = codec.converted(value)? {
        return Ok(Arg::Expr(expression));
    }
    for class in ["list", "tuple", "set", "frozenset", "dict"] {
        if builtin(c, value, class)? {
            return sequence(c, value, codec);
        }
    }
    let strict = SympifyOptions {
        strict: true,
        ..Default::default()
    };
    if let Ok(converted) = c.host.sympify_with(c.core, value, &strict) {
        if let Ok(expression) = c.convert(&converted) {
            return Ok(Arg::Expr(expression));
        }
    }
    if attr::has(c, value, "__iter__")? {
        return sequence(c, value, codec);
    }
    Ok(Arg::Other(c.host.type_name(value)))
}
pub fn iterate_expression(
    c: &Ctx<'_>,
    expression: &Expr,
    codec: &dyn ArgumentCodec,
) -> Result<Option<Vec<Expr>>> {
    let value = Value::Expr(expression.clone());
    if !attr::has(c, &value, "__iter__")? {
        return Ok(None);
    }
    let iterator = codec.iterator(c, &value)?;
    let mut result = Vec::new();
    while let Some(value) = codec.next(&iterator)? {
        result.push(match c.convert(&value) {
            Ok(value) => value,
            Err(_) => c.sympify_expr(&value)?,
        });
    }
    Ok(Some(result))
}
pub fn construct_with(
    c: &Ctx<'_>,
    class: CodegenClass,
    args: &[Value],
    kwargs: &[(String, Value)],
    codec: &dyn ArgumentCodec,
    env: &dyn Env,
) -> Result<CgResult<Expr>> {
    let args = args
        .iter()
        .map(|value| argument_with(c, value, codec))
        .collect::<Result<Vec<_>>>()?;
    let kwargs = kwargs
        .iter()
        .map(|(key, value)| Ok((key.clone(), argument_with(c, value, codec)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(bela_codegen::token::new(c.core, class, args, kwargs, env))
}
pub static CONSTRUCT: Op = Op::function(
    "_slim_vc1_codegen_construct",
    "sympy_bela._runtime._slim_vc1_codegen_construct",
    &[
        pos("class_index", Ty::Int),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Expr,
    |c, a| {
        let index = c.index(&a.value(0), "class_index")?;
        let class = usize::try_from(index)
            .ok()
            .and_then(|index| CodegenClass::ALL.get(index))
            .copied()
            .ok_or_else(|| Error::InvalidArgument("unknown codegen class index".into()))?;
        let env = super::codegen_ast_tier2::arguments::NativeEnv::new(c);
        let result = construct_with(
            c,
            class,
            &a.varargs,
            &a.varkw,
            &super::slim_vc1_geometry::NativeCodec(c),
            &env,
        )?;
        env.finish(result)
    },
)
.borrow_objects();
pub static ITERATE: Op = Op::function(
    "_slim_vc1_codegen_iterate",
    "sympy_bela._runtime._slim_vc1_codegen_iterate",
    &[pos("expression", Ty::Expr)],
    Ty::Any,
    |c, a| {
        Ok(iterate_expression(
            c,
            &c.convert(&a.value(0))?,
            &super::slim_vc1_geometry::NativeCodec(c),
        )?
        .map(|values| Value::List(values.into_iter().map(Value::Expr).collect()))
        .unwrap_or(Value::None))
    },
)
.borrow_objects();
pub static CLASS_INDEX: Op = Op::function(
    "_slim_vc1_codegen_class_index",
    "sympy_bela._runtime._slim_vc1_codegen_class_index",
    &[pos("module", Ty::Str), pos("name", Ty::Str)],
    Ty::Int,
    |c, a| {
        let module = c.string(&a.value(0), "module")?;
        let name = c.string(&a.value(1), "name")?;
        let class = CodegenClass::from_module_name(&module, &name).ok_or_else(|| {
            Error::InvalidArgument(format!("{module}.{name} is not a codegen class"))
        })?;
        Ok(Value::int(
            CodegenClass::ALL
                .iter()
                .position(|value| *value == class)
                .expect("listed") as i64,
        ))
    },
);
crate::register_ops! { CONSTRUCT, ITERATE, CLASS_INDEX }
