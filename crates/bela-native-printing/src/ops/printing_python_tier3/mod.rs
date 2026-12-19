//! Python programs: record printer names, escape identifiers, substitute and emit.
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_code_printing::code::Class;
use bela_code_printing::code::State;
use bela_printing::lambdify::KEYWORDS;

pub static PYTHON: Op = Op::function(
    "python",
    "sympy.printing.python.python",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Any,
    python,
);
pub static PRINT_PYTHON: Op = Op::function(
    "print_python",
    "sympy.printing.python.print_python",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Any,
    |c, a| {
        let function = c
            .host
            .module_value("sympy.printing.python", "python", Value::None)?;
        let value = if function.is_none() {
            python(c, a)?
        } else {
            c.host
                .call_kw_preserving(&function, vec![a.value(0)], a.varkw.clone())?
        };
        c.host.print_line(&c.host.to_str(&value)?)?;
        Ok(Value::None)
    },
);

fn names(c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
    crate::context::readers::list(c, value)?
        .iter()
        .map(|v| c.host.to_str(v))
        .collect()
}
fn escaped(name: &str, taken: &[String]) -> Option<String> {
    if !KEYWORDS.contains(&name) {
        return None;
    }
    let mut name = name.to_string();
    loop {
        name.push('_');
        if !taken.contains(&name) {
            return Some(name);
        }
    }
}
fn extend(state: &mut State, next: State) {
    for name in next.symbols {
        if !state.symbols.contains(&name) {
            state.symbols.push(name);
        }
    }
    for name in next.functions {
        if !state.functions.contains(&name) {
            state.functions.push(name);
        }
    }
}
/// PythonPrinter's builtin container/scalar dispatch; expression leaves use
/// the same engine printer as the runtime's printer class.
fn native_print(
    c: &Ctx<'_>,
    value: &Value,
    settings: &[(&str, bela_core::Expr)],
    state: &mut State,
) -> Result<String> {
    if let Value::Shared(object) = value
        && let Some(matrix) = bela_native_matrix_support::storage::matrix(object)?
    {
        let class = match object.kind() {
            "MutableSparseMatrix" => matrix_owner::MatrixClass::MutableSparse,
            "ImmutableDenseMatrix" => matrix_owner::MatrixClass::ImmutableDense,
            "ImmutableSparseMatrix" => matrix_owner::MatrixClass::ImmutableSparse,
            _ => matrix_owner::MatrixClass::MutableDense,
        };
        return native_print(
            c,
            &matrix_owner::values::from_arc(std::sync::Arc::new((matrix, class))),
            settings,
            state,
        );
    }
    let sequence =
        |values: &[Value], open: &str, close: &str, state: &mut State| -> Result<String> {
            let mut parts = Vec::new();
            for value in values {
                parts.push(native_print(c, value, settings, state)?);
            }
            let comma = if open == "(" && parts.len() == 1 {
                ","
            } else {
                ""
            };
            Ok(format!("{open}{}{comma}{close}", parts.join(", ")))
        };
    match value {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let matrix = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            let name = match matrix.1 {
                matrix_owner::MatrixClass::MutableDense
                | matrix_owner::MatrixClass::Receiver
                | matrix_owner::MatrixClass::ReceiverMutable => "MutableDenseMatrix",
                matrix_owner::MatrixClass::MutableSparse => "MutableSparseMatrix",
                matrix_owner::MatrixClass::ImmutableDense => "ImmutableDenseMatrix",
                matrix_owner::MatrixClass::ImmutableSparse => "ImmutableSparseMatrix",
            };
            if (matrix.0.rows == 0) != (matrix.0.cols == 0) {
                return Ok(format!("{name}({}, {}, [])", matrix.0.rows, matrix.0.cols));
            }
            let rows = (0..matrix.0.rows)
                .map(|row| {
                    Value::List(
                        (0..matrix.0.cols)
                            .map(|col| {
                                Value::Expr(matrix.0.data[row * matrix.0.cols + col].clone())
                            })
                            .collect(),
                    )
                })
                .collect::<Vec<_>>();
            Ok(format!("{name}({})", sequence(&rows, "[", "]", state)?))
        }
        Value::List(values) => sequence(values, "[", "]", state),
        Value::Tuple(values) => sequence(values, "(", ")", state),
        Value::Dict(values) => {
            let mut parts = Vec::new();
            for (key, value) in values {
                parts.push(format!(
                    "{}: {}",
                    native_print(c, key, settings, state)?,
                    native_print(c, value, settings, state)?
                ));
            }
            Ok(format!("{{{}}}", parts.join(", ")))
        }
        Value::Str(_) | Value::None | Value::Bool(_) | Value::Float(_) => c.host.repr(value),
        _ => {
            let item = super::printing::values::code_item(c.core, value, false)?;
            let (text, next) = bela_code_printing::code::api::class_raw_item_with_state(
                Class::PyPrinter,
                &item,
                settings,
            )?;
            extend(state, next);
            Ok(text)
        }
    }
}
fn constructor(c: &Ctx<'_>, name: &str, text: &str) -> Result<Value> {
    // Runtime module rebinding is explicit caller policy, not a replacement
    // for the native default constructor.
    let factory = c.host.module_value("sympy", name, Value::None)?;
    if !factory.is_none() {
        return c
            .host
            .call_kw_preserving(&factory, vec![Value::str(text)], vec![]);
    }
    Ok(if name == "Symbol" {
        Value::Expr(c.core.symbol(text))
    } else {
        Value::Expr(bela_core::raw::function_class(
            c.core,
            &bela_core::raw::FunctionRef::Head(bela_core::function::FunctionHead::undefined(
                text,
                &[],
            )?),
        ))
    })
}
fn python(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let class = c
        .host
        .module_value("sympy.printing.python", "PythonPrinter", Value::None)?;
    let printer = if class.is_none() {
        None
    } else {
        let settings = c.host.dictionary(
            a.varkw
                .iter()
                .map(|(k, v)| (Value::str(k), v.clone()))
                .collect(),
        )?;
        Some(c.host.call_kw_preserving(&class, vec![settings], vec![])?)
    };
    let (printed, symbols, functions) = if let Some(printer) = &printer {
        let printed =
            c.host
                .call_method_preserving(printer, "doprint", vec![expr.clone()], vec![])?;
        let symbols = names(c, &crate::object::attr::get(c, printer, "symbols")?)?;
        let functions = names(c, &crate::object::attr::get(c, printer, "functions")?)?;
        (printed, symbols, functions)
    } else {
        for (name, _) in &a.varkw {
            if !matches!(name.as_str(), "order" | "perm_cyclic") {
                return Err(Error::Type(format!("Unknown setting '{name}'.")).into());
            }
        }
        let settings = a
            .varkw
            .iter()
            .filter(|(name, _)| name != "perm_cyclic")
            .map(|(k, v)| Ok((k.as_str(), super::printing::setting_expr(c.core, v)?)))
            .collect::<Result<Vec<_>>>()?;
        // Validate settings even when the object has no expression leaves.
        let (_, mut state) = bela_code_printing::code::api::class_raw_item_with_state(
            Class::PyPrinter,
            &bela_code_printing::code::Item::Expr(c.core.integer(0)),
            &settings,
        )?;
        let text = native_print(c, &expr, &settings, &mut state)?;
        let functions = state
            .functions
            .into_iter()
            // Source tests module attribute presence, not function aliases or
            // the operation registry (which also contains nonexported names).
            .filter(|name| {
                !include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/src/ops/printing_python_namespace.txt"
                ))
                .lines()
                .filter(|export| !export.starts_with('#'))
                .any(|export| export == name.as_str())
            })
            .collect();
        (Value::str(&text), state.symbols, functions)
    };
    let taken = symbols
        .iter()
        .chain(&functions)
        .cloned()
        .collect::<Vec<_>>();
    let mut renamings = Vec::new();
    let mut result = String::new();
    for name in &symbols {
        let mut new = name.clone();
        if name.contains('{') {
            new = name.replace(['{', '}'], "");
            renamings.push((constructor(c, "Symbol", name)?, Value::str(&new)));
        }
        if let Some(escaped) = escaped(&new, &taken) {
            // Assignment evaluates its RHS before the dictionary key.
            let replacement = constructor(c, "Symbol", &escaped)?;
            let old = constructor(c, "Symbol", name)?;
            if let Some((_, value)) = renamings.iter_mut().find(|(key, _)| {
                c.host.same_object(key, &old) || c.host.eq(key, &old).unwrap_or(false)
            }) {
                *value = replacement;
            } else {
                renamings.push((old, replacement));
            }
            new = escaped;
        }
        result.push_str(&format!("{new} = Symbol('{name}')\n"));
    }
    for name in &functions {
        let mut new = name.clone();
        if let Some(escaped) = escaped(name, &taken) {
            let replacement = constructor(c, "Function", &escaped)?;
            let old = constructor(c, "Function", name)?;
            renamings.push((old, replacement));
            new = escaped;
        }
        result.push_str(&format!("{new} = Function('{name}')\n"));
    }
    let shown = if renamings.is_empty() {
        printed
    } else {
        let mapping = c.host.dictionary(renamings)?;
        if printer.is_none() && !matches!(expr, Value::Expr(_)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'subs'",
                c.host.type_name(&expr)
            ))
            .into());
        }
        c.host
            .call_method_preserving(&expr, "subs", vec![mapping], vec![])?
    };
    let text = if let Some(printer) = &printer {
        let stringify = crate::object::attr::get(c, printer, "_str")?;
        let value = c.host.call_kw_preserving(&stringify, vec![shown], vec![])?;
        c.host.to_str(&value)?
    } else {
        c.host.to_str(&shown)?
    };
    result.push_str("e = ");
    result.push_str(&text);
    Ok(Value::str(&result))
}
crate::register_ops! { PYTHON, PRINT_PYTHON }
