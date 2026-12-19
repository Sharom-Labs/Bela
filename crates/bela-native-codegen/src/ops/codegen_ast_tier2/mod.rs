//! Type inference, dependency ordering and attribute lookup for the code AST.
use bela_codegen::prelude::TypesContext as _;
#[allow(unused_imports)]
use bela_codegen::prelude::*;

use crate::object::iter;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_codegen::Arg;
use bela_codegen::CgError;
use bela_codegen::CodegenClass;
use bela_codegen::block;
use bela_codegen::token;
use bela_codegen::types;
pub mod arguments;
use bela_core::{Error, Expr};

pub static TYPE_FROM_EXPR: Op = Op::method(
    "Type.from_expr",
    "sympy.codegen.ast.Type.from_expr",
    "Type",
    &[pos("cls", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    type_from_expr,
)
.classmethod();

fn type_from_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Inference is not sympification: strings and containers must not turn
    // into numbers. Preserve Python bool versus symbolic Boolean atoms too.
    let original = a.value(1);
    let value = if matches!(original, Value::Foreign(_)) {
        c.host.numeric_payload(&original)?.unwrap_or(original)
    } else {
        original
    };
    if matches!(value, Value::Float(_)) {
        return Ok(Value::Expr(
            c.core.codegen_predefined_type("real").expect("predefined"),
        ));
    }
    if matches!(value, Value::Foreign(_)) {
        for (flag, name) in [
            ("is_integer", "integer"),
            ("is_real", "real"),
            ("is_complex", "complex"),
        ] {
            if let Some(flag) = c.host.optional_attribute(&value, flag)? {
                if c.truthy(&flag)? {
                    return Ok(Value::Expr(
                        c.core.codegen_predefined_type(name).expect("predefined"),
                    ));
                }
            }
            if name == "real" && c.host.primitive_complex(&value)?.is_some() {
                return Ok(Value::Expr(
                    c.core
                        .codegen_predefined_type("complex")
                        .expect("predefined"),
                ));
            }
        }
        if let Some(flag) = c.host.optional_attribute(&value, "is_Relational")? {
            if c.truthy(&flag)? {
                return Ok(Value::Expr(
                    c.core.codegen_predefined_type("bool").expect("predefined"),
                ));
            }
        }
    }
    let arg = match &value {
        Value::None => Arg::None,
        Value::Bool(b) => Arg::Bool(*b),
        Value::Str(s) => Arg::Str(s.to_string()),
        Value::Expr(_) | Value::Int(_) | Value::Float(_) => Arg::Expr(c.convert(&value)?),
        _ => Arg::Other(c.host.type_name(&value)),
    };
    expression(c, types::from_arg(c.core, &arg))
}

pub static CODEBLOCK_TOPOLOGICAL_SORT: Op = Op::method(
    "CodeBlock.topological_sort",
    "sympy.codegen.ast.CodeBlock.topological_sort",
    "CodeBlock",
    &[pos("cls", Ty::Any), pos("assignments", Ty::Any)],
    Ty::Any,
    codeblock_topological_sort,
)
.classmethod();

fn codeblock_topological_sort(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let assignments = a.value(1);
    let assignments = match &assignments {
        Value::Expr(e) if bela_codegen::codegen_class(e) == Some(CodegenClass::CodeBlock) => {
            Value::List(e.args().iter().cloned().map(Value::Expr).collect())
        }
        _ => assignments,
    };
    // SymPy iterates separately for validation and ordering. In particular,
    // a one-shot iterator is exhausted by validation, not materialized first.
    let first = iter::of(c, &assignments)?;
    while let Some(item) = c.host.next_item(&first)? {
        if !matches!(&item, Value::Expr(e) if bela_codegen::codegen_class(e) == Some(CodegenClass::Assignment))
        {
            return Err(Error::NotImplemented(
                "CodeBlock.topological_sort only supports Assignments".into(),
            )
            .into());
        }
    }
    let second = iter::of(c, &assignments)?;
    while let Some(item) = c.host.next_item(&second)? {
        if matches!(&item, Value::Expr(e) if bela_codegen::codegen_class(e).is_some_and(CodegenClass::is_aug_assignment))
        {
            return Err(Error::NotImplemented(
                "CodeBlock.topological_sort does not yet work with AugmentedAssignments".into(),
            )
            .into());
        }
    }
    let items = iter::items(c, &assignments)?
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    expression(c, block::topological_sort_block(c.core, &items))
}

pub static NODE_ATTR_PARAMS: Op = Op::method(
    "Node.attr_params",
    "sympy.codegen.ast.Node.attr_params",
    "Node",
    &[pos("self", Ty::Any), pos("looking_for", Ty::Any)],
    Ty::Any,
    node_attr_params,
);

fn node_attr_params(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let node = c.convert(&a.value(0))?;
    let name = c.host.to_str(&a.value(1))?;
    Ok(types::attr_params(&node, &name).map_or(Value::None, Value::Expr))
}

fn expression(c: &Ctx<'_>, result: std::result::Result<Expr, CgError>) -> Result<Value> {
    match result {
        Ok(e) => Ok(Value::Expr(e)),
        Err(CgError::Core(e)) => Err(e.into()),
        Err(CgError::CannotAssign(lhs)) => {
            let class = if c.host.exports_containers() {
                let class = c.host.get_attr(&Value::Expr(lhs), "__class__")?;
                c.host.to_str(&class)?
            } else {
                // Runtime-less AST construction has no Python __class__ lookup.
                bela_printing::sympy_type_repr(&lhs)
            };
            Err(Error::Type(format!("Cannot assign to lhs of type {class}.")).into())
        }
    }
}

crate::register_ops! {
    TYPE_FROM_EXPR,
    CODEBLOCK_TOPOLOGICAL_SORT,
    NODE_ATTR_PARAMS,
    VARIABLE_DEDUCED,
    VARIABLE_AS_DECLARATION,
    CODEGEN_NEW,
    COMPLEXBASETYPE_CAST_NOCHECK,
    FLOATTYPE_CAST_NOCHECK,
    STRING_KWARGS,
    TOKEN_KWARGS,
    FUNCTIONDEFINITION_FROM_FUNCTIONPROTOTYPE,
    FUNCTIONPROTOTYPE_FROM_FUNCTIONDEFINITION,
}

/// `deduced(cls, symbol, value=None, attrs=(), cast_check=True)`
pub static VARIABLE_DEDUCED: Op = Op::method(
    "Variable.deduced",
    "sympy.codegen.ast.Variable.deduced",
    "Variable",
    &[
        pos("cls", Ty::Any),
        pos("symbol", Ty::Any),
        opt("value", Ty::Any, Lit::None),
        opt("attrs", Ty::Any, Lit::EmptyTuple),
        opt("cast_check", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    variable_deduced,
)
.classmethod();

fn variable_deduced(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let name = match &cls {
        Value::Class(name) | Value::Str(name) => {
            name.rsplit('.').next().unwrap_or(name).to_string()
        }
        _ => c.host.to_str(&c.host.get_attr(&cls, "__name__")?)?,
    };
    let cls = CodegenClass::from_name(&name).unwrap_or(CodegenClass::Variable);
    let symbol = arguments::argument(c, &a.value(1))?;
    let value = arguments::argument(c, &a.value(2))?;
    let attrs = arguments::argument(c, &a.value(3))?;
    let cast_check = c.truthy(&a.value(4))?;
    let env = arguments::NativeEnv::new(c);
    env.finish(token::deduced(
        c.core,
        cls,
        symbol,
        value,
        Some(attrs),
        cast_check,
        &env,
    ))
}

/// `as_Declaration(self, **kwargs)`
pub static VARIABLE_AS_DECLARATION: Op = Op::method(
    "Variable.as_Declaration",
    "sympy.codegen.ast.Variable.as_Declaration",
    "Variable",
    &[pos("self", Ty::Any), varkw("kwargs")],
    Ty::Any,
    variable_as_declaration,
);

fn variable_as_declaration(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let variable = c.convert(&a.value(0))?;
    let class = bela_codegen::codegen_class(&variable)
        .ok_or_else(|| Error::Type("expected a Variable".into()))?;
    let mut fields = codegen_fields(
        c,
        &Value::Expr(variable),
        &Value::Tuple(vec![]),
        &Value::None,
    )?;
    for (name, value) in &a.varkw {
        if let Some((_, existing)) = fields.iter_mut().find(|(key, _)| key == name) {
            *existing = value.clone();
        } else {
            fields.push((name.clone(), value.clone()));
        }
    }
    let rebuilt = construct_codegen(c, class, fields)?;
    let env = arguments::NativeEnv::new(c);
    env.finish(token::new(
        c.core,
        CodegenClass::Declaration,
        vec![Arg::Expr(c.convert(&rebuilt)?)],
        vec![],
        &env,
    ))
}

/// `cast_nocheck(self, value)`
pub static COMPLEXBASETYPE_CAST_NOCHECK: Op = Op::method(
    "ComplexBaseType.cast_nocheck",
    "sympy.codegen.ast.ComplexBaseType.cast_nocheck",
    "ComplexBaseType",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    complexbasetype_cast_nocheck,
);

fn complexbasetype_cast_nocheck(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cast_nocheck(c, a)
}

/// `cast_nocheck(self, value)`
pub static FLOATTYPE_CAST_NOCHECK: Op = Op::method(
    "FloatType.cast_nocheck",
    "sympy.codegen.ast.FloatType.cast_nocheck",
    "FloatType",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    floattype_cast_nocheck,
);

fn floattype_cast_nocheck(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cast_nocheck(c, a)
}

/// `kwargs(self, exclude=(), apply=None)`
pub static STRING_KWARGS: Op = Op::method(
    "String.kwargs",
    "sympy.codegen.ast.String.kwargs",
    "String",
    &[
        pos("self", Ty::Any),
        opt("exclude", Ty::Any, Lit::EmptyTuple),
        opt("apply", Ty::Any, Lit::None),
    ],
    Ty::Any,
    string_kwargs,
);

fn string_kwargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::Dict(vec![]))
}

/// `kwargs(self, exclude=(), apply=None)`
pub static TOKEN_KWARGS: Op = Op::method(
    "Token.kwargs",
    "sympy.codegen.ast.Token.kwargs",
    "Token",
    &[
        pos("self", Ty::Any),
        opt("exclude", Ty::Any, Lit::EmptyTuple),
        opt("apply", Ty::Any, Lit::None),
    ],
    Ty::Any,
    token_kwargs,
);

fn token_kwargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Dict(
        codegen_fields(c, &a.value(0), &a.value(1), &a.value(2))?
            .into_iter()
            .map(|(name, value)| (Value::str(&name), value))
            .collect(),
    ))
}

/// `from_FunctionPrototype(cls, func_proto, body)`
pub static FUNCTIONDEFINITION_FROM_FUNCTIONPROTOTYPE: Op = Op::method(
    "FunctionDefinition.from_FunctionPrototype",
    "sympy.codegen.ast.FunctionDefinition.from_FunctionPrototype",
    "FunctionDefinition",
    &[
        pos("cls", Ty::Any),
        pos("func_proto", Ty::Any),
        pos("body", Ty::Any),
    ],
    Ty::Any,
    functiondefinition_from_functionprototype,
)
.classmethod();

fn functiondefinition_from_functionprototype(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    convert_function(
        c,
        a,
        CodegenClass::FunctionPrototype,
        CodegenClass::FunctionDefinition,
    )
}

/// `from_FunctionDefinition(cls, func_def)`
pub static FUNCTIONPROTOTYPE_FROM_FUNCTIONDEFINITION: Op = Op::method(
    "FunctionPrototype.from_FunctionDefinition",
    "sympy.codegen.ast.FunctionPrototype.from_FunctionDefinition",
    "FunctionPrototype",
    &[pos("cls", Ty::Any), pos("func_def", Ty::Any)],
    Ty::Any,
    functionprototype_from_functiondefinition,
)
.classmethod();

fn functionprototype_from_functiondefinition(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    convert_function(
        c,
        a,
        CodegenClass::FunctionDefinition,
        CodegenClass::FunctionPrototype,
    )
}

fn cast_nocheck(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ty = c.convert(&a.value(0))?;
    let value = arguments::argument(c, &a.value(1))?;
    let env = arguments::NativeEnv::new(c);
    env.finish_cast(types::cast_nocheck(c.core, &ty, &value, &env))
}

fn codegen_fields(
    c: &Ctx<'_>,
    object: &Value,
    exclude: &Value,
    apply: &Value,
) -> Result<Vec<(String, Value)>> {
    // User Token subclasses carry their field declaration in the runtime.
    // Access it through the same ordinary protocols as Python's kwargs.
    if matches!(object, Value::Foreign(_)) {
        let fields = c.host.get_attr(object, "_fields")?;
        let mut result = vec![];
        for field in iter::items(c, &fields)? {
            if field_excluded(c, exclude, &field)? {
                continue;
            }
            let name = c.host.to_str(&field)?;
            let mut value = c.host.get_attr(object, &name)?;
            if !matches!(apply, Value::None) {
                value = c.call_value(apply, vec![value])?;
            }
            result.push((name, value));
        }
        return Ok(result);
    }
    let expr = c.convert(object)?;
    let class = bela_codegen::codegen_class(&expr)
        .ok_or_else(|| Error::Type("expected a codegen Token".into()))?;
    let mut result = vec![];
    for field in bela_codegen::fields::fields(class) {
        if field_excluded(c, exclude, &Value::str(field.name))? {
            continue;
        }
        let mut value = if class.is_string() && field.name == "text" {
            Value::str(types::text(&expr).unwrap_or_default())
        } else {
            Value::Expr(
                types::field(&expr, field.name)
                    .ok_or_else(|| Error::Attribute(field.name.into()))?
                    .clone(),
            )
        };
        if !matches!(apply, Value::None) {
            value = c.call_value(apply, vec![value])?;
        }
        result.push((field.name.to_string(), value));
    }
    Ok(result)
}

fn field_excluded(c: &Ctx<'_>, exclude: &Value, field: &Value) -> Result<bool> {
    if matches!(exclude, Value::None) {
        return Err(Error::Type(
            "argument of type 'NoneType' is not a container or iterable".into(),
        )
        .into());
    }
    crate::object::slot::contains(c, exclude, field)
}

fn construct_codegen(
    c: &Ctx<'_>,
    class: CodegenClass,
    fields: Vec<(String, Value)>,
) -> Result<Value> {
    let fields = fields
        .iter()
        .map(|(name, value)| Ok((name.clone(), arguments::argument(c, value)?)))
        .collect::<Result<Vec<_>>>()?;
    let env = arguments::NativeEnv::new(c);
    env.finish(token::new(c.core, class, vec![], fields, &env))
}

fn convert_function(
    c: &Ctx<'_>,
    a: &Args,
    input: CodegenClass,
    output: CodegenClass,
) -> Result<Value> {
    let value = a.value(1);
    let valid = match &value {
        Value::Expr(e) => {
            bela_codegen::codegen_class(e).is_some_and(|class| class.is_subclass(input))
        }
        _ => false,
    };
    if !valid {
        let parameter = if input == CodegenClass::FunctionDefinition {
            "func_def"
        } else {
            "func_proto"
        };
        return Err(Error::Type(format!(
            "{parameter} is not an instance of {}",
            input.name()
        ))
        .into());
    }
    let exclude = if output == CodegenClass::FunctionPrototype {
        Value::Tuple(vec![Value::str("body")])
    } else {
        Value::Tuple(vec![])
    };
    let mut fields = codegen_fields(c, &value, &exclude, &Value::None)?;
    if output == CodegenClass::FunctionDefinition {
        fields.push(("body".into(), a.value(2)));
    }
    let cls = a.value(0);
    let name = match &cls {
        Value::Class(name) | Value::Str(name) => {
            name.rsplit('.').next().unwrap_or(name).to_string()
        }
        _ => c.host.to_str(&c.host.get_attr(&cls, "__name__")?)?,
    };
    if let Some(class) = CodegenClass::from_name(&name) {
        construct_codegen(c, class, fields)
    } else {
        // A caller-defined subclass owns its constructor and result identity.
        c.host.call_object_kw(&cls, vec![], fields)
    }
}

/// Checked construction for typed fixtures and clients without a Python class.
pub static CODEGEN_NEW: Op = Op::function(
    "_codegen_new",
    "sympy_bela._runtime.codegen_new",
    &[pos("name", Ty::Str), pos("args", Ty::Any)],
    Ty::Any,
    codegen_new,
);
fn codegen_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.host.to_str(&a.value(0))?;
    let class = CodegenClass::from_name(&name)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown codegen class {name}")))?;
    let args = iter::items(c, &a.value(1))?
        .iter()
        .map(|value| arguments::argument(c, value))
        .collect::<Result<Vec<_>>>()?;
    let env = arguments::NativeEnv::new(c);
    env.finish(token::new(c.core, class, args, vec![], &env))
}
