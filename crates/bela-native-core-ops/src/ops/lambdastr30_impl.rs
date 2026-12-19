//! Lambda source composition. Runtime calls below are primitive inspection or
//! explicit caller printers; default symbolic math uses shared operations.
use super::*;
use crate::object::{attr, base, callable};

const MODULE: &str = "sympy.utilities.lambdify";
static FLATTEN: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("sympy.utilities.iterables.flatten");

// Borrowed arguments retain the runtime's None object as well as native None.
fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}

/// The source's primitive iterable predicate, with the exact local exclusion
/// tuple for nested arguments. A rebound predicate remains a runtime callback.
fn iterable(c: &Ctx<'_>, value: &Value, mode: u8) -> Result<bool> {
    if c.host.exports_containers() {
        let predicate = base::global_value(c, MODULE, "iterable", Value::None)?;
        let kwargs = if mode != 0 {
            vec![(
                "exclude".into(),
                base::global_value(
                    c,
                    MODULE,
                    if mode == 1 {
                        "_lambdastr_excluded"
                    } else {
                        "_lambdastr_flat_excluded"
                    },
                    Value::None,
                )?,
            )]
        } else {
            vec![]
        };
        let answer = c
            .host
            .call_kw_preserving(&predicate, vec![value.clone()], kwargs)?;
        return c.truthy(&answer);
    }
    if let Some(flag) = c.host.optional_attribute(value, "_iterable")? {
        return c.truthy(&flag);
    }
    if mode != 0 && (matches!(value, Value::Dict(_)) || crate::object::dict::of(value).is_some()) {
        return Ok(true);
    }
    if mode != 0
        && c.host
            .instance_of(value, &Value::Class("DeferredVector".into()))?
    {
        return Ok(false);
    }
    Ok(crate::object::list::of(value).is_some()
        || c.host.iterable(value)?
        || (mode == 2 && c.host.supports_iteration(value)?))
}

fn source_type(c: &Ctx<'_>, module: &str, name: &str) -> Result<Value> {
    base::global_value(c, module, name, Value::Class(name.into()))
}

fn basic(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    c.host
        .instance_of(value, &source_type(c, "sympy.core.basic", "Basic")?)
}

/// Actual source local lambda, retaining its lexical printer value. Classes
/// are constructed for each invocation, not eagerly or just once per request.
pub static PRINT_LOCAL: Op = Op::function(
    "_lambdastr_print_local",
    "sympy_bela._runtime.lambdastr_print_local",
    &[pos("printer", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let mut printer = crate::object::slot::get_item(c, &a.value(0), &Value::int(0))?;
        if c.host.is_type(&printer) {
            printer = c.call_value(&printer, vec![])?;
        }
        attr::call(c, &printer, "doprint", vec![a.value(1)])
    },
)
.borrow_objects();

fn printer(c: &Ctx<'_>, printer: Value) -> Result<Value> {
    if none(c, &printer) {
        return c
            .host
            .module_operation("sympy.printing.lambdarepr", "lambdarepr");
    }
    if c.host.is_function(&printer) || callable::function_of(&printer).is_some() {
        return Ok(printer);
    }
    Ok(callable::function(callable::Function {
        op: &PRINT_LOCAL,
        captures: Value::Tuple(vec![printer]),
        capture_names: &["printer"],
        defaults: vec![],
        name: "<lambda>",
        qualname: "lambdastr.<locals>.<lambda>",
        module: MODULE,
    }))
}

fn print(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<Value> {
    let result = if matches!(printer, Value::Builtin("lambdarepr")) {
        super::super::lambda26::LAMBDAREPR.run(
            c,
            &crate::bind(
                &super::super::lambda26::LAMBDAREPR,
                vec![value.clone()],
                Vec::<(String, Value)>::new(),
            )?,
        )?
    } else {
        c.call_value(printer, vec![value.clone()])?
    };
    Ok(result)
}

/// The shared private helper, including its live recursive module binding.
pub fn recursive(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<Value> {
    if basic(c, value)?
        || c.host
            .instance_of(value, &Value::Class("MatrixBase".into()))?
    {
        return print(c, printer, value);
    }
    if iterable(c, value, 0)? {
        let is_list = matches!(value, Value::List(_))
            || crate::object::list::of(value).is_some()
            || c.host.instance_of(value, &Value::Class("list".into()))?;
        let (left, right) = if is_list {
            ("[", "]")
        } else if c.host.is_tuple(value)? {
            if !c.truthy(value)? {
                return Ok(Value::str("()"));
            }
            ("(", ",)")
        } else {
            let class = c.host.class_of(value)?;
            return Err(Error::NotImplemented(format!(
                "unhandled type: {}, {}",
                c.host.to_str(&class)?,
                c.host.to_str(value)?
            ))
            .into());
        };
        let iterator = c.host.iterator(value)?;
        let mut results = vec![];
        while let Some(value) = c.host.next_object(&iterator)? {
            results.push(recursive_live(c, printer, &value)?);
        }
        let mut parts = vec![];
        for (index, result) in results.iter().enumerate() {
            if !c.host.instance_of(result, &Value::Class("str".into()))? {
                return Err(Error::Type(format!(
                    "sequence item {index}: expected str instance, {} found",
                    c.host.type_name(result)
                ))
                .into());
            }
            parts.push(c.host.to_str(result)?);
        }
        return Ok(Value::str(&format!("{left}{}{right}", parts.join(", "))));
    }
    if c.host.instance_of(value, &Value::Class("str".into()))? {
        return Ok(value.clone());
    }
    print(c, printer, value)
}

fn recursive_live(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<Value> {
    base::call_helper(
        c,
        MODULE,
        "_recursive_to_string",
        vec![printer.clone(), value.clone()],
        |c, args| recursive(c, &args[0], &args[1]),
    )
}

fn dummy(c: &Ctx<'_>, name: Option<&str>) -> Result<Value> {
    Ok(Value::Expr(c.core.dummy(name, &[], None)?))
}

fn sub_args(c: &Ctx<'_>, args: &Value, substitutions: &mut Vec<(Value, Value)>) -> Result<String> {
    if c.host.instance_of(args, &Value::Class("str".into()))?
        || c.host
            .instance_of(args, &Value::Class("DeferredVector".into()))?
    {
        return c.host.to_str(args);
    }
    if iterable(c, args, 0)? {
        let mut parts = vec![];
        let iterator = c.host.iterator(args)?;
        while let Some(value) = c.host.next_object(&iterator)? {
            parts.push(sub_args(c, &value, substitutions)?);
        }
        return Ok(parts.join(","));
    }
    if c.host
        .instance_of(args, &source_type(c, "sympy.core.function", "Function")?)?
        || c.host
            .instance_of(args, &source_type(c, "sympy.core.symbol", "Symbol")?)?
        || c.host
            .instance_of(args, &source_type(c, "sympy.core.function", "Derivative")?)?
    {
        let d = dummy(c, None)?;
        substitutions.push((args.clone(), d.clone()));
        return c.host.to_str(&d);
    }
    c.host.to_str(args)
}

fn sub_expr(c: &Ctx<'_>, expr: &Value, substitutions: &[(Value, Value)]) -> Result<Value> {
    let expr = c.host.sympify(c.core, expr)?;
    if basic(c, &expr)? {
        return attr::call(
            c,
            &expr,
            "xreplace",
            vec![Value::Dict(substitutions.to_vec())],
        );
    }
    if c.host.instance_of(&expr, &Value::Class("list".into()))?
        || matches!(expr, Value::List(_))
        || crate::object::list::of(&expr).is_some()
    {
        let mut result = vec![];
        let iterator = c.host.iterator(&expr)?;
        while let Some(value) = c.host.next_object(&iterator)? {
            result.push(sub_expr(c, &value, substitutions)?);
        }
        return Ok(Value::List(result));
    }
    Ok(expr)
}

fn indexes(
    c: &Ctx<'_>,
    args: &Value,
    prefix: &[usize],
    result: &mut Vec<Vec<usize>>,
) -> Result<()> {
    let iterator = c.host.iterator(args)?;
    let mut i = 0;
    while let Some(value) = c.host.next_object(&iterator)? {
        let mut path = prefix.to_vec();
        path.push(i);
        if iterable(c, &value, 1)? {
            indexes(c, &value, &path, result)?;
        } else {
            result.push(path);
        }
        i += 1;
    }
    Ok(())
}

pub fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = a.value(0);
    let mut expr = a.value(1);
    let selected = printer(c, a.value(2))?;
    let dummify = if none(c, &a.value(3)) {
        let values = if iterable(c, &args, 1)? {
            args.clone()
        } else {
            Value::List(vec![args.clone()])
        };
        let iterator = c.host.iterator(&values)?;
        let mut yes = false;
        while let Some(value) = c.host.next_object(&iterator)? {
            if basic(c, &value)? {
                let atoms = attr::call(
                    c,
                    &value,
                    "atoms",
                    vec![
                        source_type(c, "sympy.core.function", "Function")?,
                        source_type(c, "sympy.core.function", "Derivative")?,
                    ],
                )?;
                if c.truthy(&atoms)? {
                    yes = true;
                    break;
                }
            }
        }
        yes
    } else {
        c.truthy(&a.value(3))?
    };
    if iterable(c, &args, 1)? {
        let iterator = c.host.iterator(&args)?;
        let mut nested = false;
        while let Some(value) = c.host.next_object(&iterator)? {
            if iterable(c, &value, 1)? {
                nested = true;
                break;
            }
        }
        if nested {
            let mut names = vec![];
            for i in 0..crate::object::slot::len(c, &args)? {
                names.push(c.host.to_str(&dummy(c, Some(&i.to_string()))?)?);
            }
            let mut paths = vec![];
            indexes(c, &args, &[], &mut paths)?;
            let indexed = paths
                .iter()
                .map(|path| {
                    format!(
                        "{}{}",
                        names[path[0]],
                        path[1..]
                            .iter()
                            .map(|i| format!("[{i}]"))
                            .collect::<String>()
                    )
                })
                .collect::<Vec<_>>();
            let flat = base::call_helper(c, MODULE, "flatten", vec![args.clone()], |c, args| {
                let op = &FLATTEN;
                op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
            })?;
            let original = a.value(2);
            let current = c.host.module_operation(MODULE, "lambdastr")?;
            let positional = vec![flat, expr];
            let keywords = vec![
                ("printer".into(), original),
                ("dummify".into(), Value::Bool(dummify)),
            ];
            let recursive = if matches!(current, Value::Builtin("lambdastr")) {
                super::LAMBDASTR.run(c, &crate::bind(&super::LAMBDASTR, positional, keywords)?)?
            } else {
                c.host.call_kw_preserving(&current, positional, keywords)?
            };
            return Ok(Value::str(&format!(
                "lambda {}: ({})({})",
                names.join(","),
                c.host.to_str(&recursive)?,
                indexed.join(",")
            )));
        }
    }
    let mut substitutions = vec![];
    let argstr = if dummify {
        sub_args(c, &args, &mut substitutions)?
    } else if c.host.instance_of(&args, &Value::Class("str".into()))? {
        c.host.to_str(&args)?
    } else if iterable(c, &args, 2)? {
        let iterator = c.host.iterator(&args)?;
        let mut names = vec![];
        while let Some(value) = c.host.next_object(&iterator)? {
            names.push(c.host.to_str(&value)?);
        }
        names.join(",")
    } else {
        c.host.to_str(&args)?
    };
    if dummify && !c.host.instance_of(&expr, &Value::Class("str".into()))? {
        expr = sub_expr(c, &expr, &substitutions)?;
    }
    let expression = recursive_live(c, &selected, &expr)?;
    Ok(Value::str(&format!(
        "lambda {argstr}: ({})",
        c.host.to_str(&expression)?
    )))
}
