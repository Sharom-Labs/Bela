//! LaTeX host objects. All callbacks use ordinary attributes and call slots.
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::latex::{latex_escape, slim_pr2 as layout, symbols};

fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(it),
    }
}
fn setting(c: &Ctx<'_>, p: &Value, key: &str) -> Result<Value> {
    let settings = attr::get(c, p, "_settings")?;
    super::slim_pr2_settings::plain(c, base::call_on_class(c, base::Base::Named("builtins", "dict"), "get", vec![settings, Value::str(key)], vec![])?)
}
fn split_disabled(c: &Ctx<'_>, p: &Value) -> Result<bool> {
    let settings = attr::get(c, p, "_settings")?;
    match slot::get_item(c, &settings, &Value::str("disable_split_super_sub")) {
        Ok(value) => c.truthy(&value),
        Err(_) => Ok(false),
    }
}
fn print(c: &Ctx<'_>, p: &Value, value: &Value) -> Result<String> {
    let printed = attr::call(c, p, "_print", vec![value.clone()])?;
    match c.string_value(&printed) {
        Some(text) => Ok(text),
        None => c.host.to_str(&printed),
    }
}
fn print_all(c: &Ctx<'_>, p: &Value, values: &Value) -> Result<Vec<String>> {
    let iterator = iter::of(c, values)?;
    let mut parts = Vec::new();
    while let Some(value) = next(c, &iterator)? { parts.push(print(c, p, &value)?); }
    Ok(parts)
}
fn separator(c: &Ctx<'_>, p: &Value) -> Result<&'static str> {
    match c.string_value(&setting(c, p, "decimal_separator")?).as_deref() {
        Some("comma") => Ok(";"),
        Some("period") => Ok(","),
        _ => Err(Error::InvalidArgument("Unknown Decimal Separator".into()).into()),
    }
}
fn sorted(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let key = c.host.module_value("sympy_bela.core.sorting", "default_sort_key", Value::None)?;
    let sort = c.host.module_value("builtins", "sorted", Value::None)?;
    c.host.call_object_kw(&sort, vec![values.clone()], vec![("key".into(), key)])
}
fn size(c: &Ctx<'_>, value: &Value, _name: &str) -> Result<usize> {
    super::slim_pr2_settings::size_value(c, value)
}
fn matrix_contents(c: &Ctx<'_>, p: &Value, matrix: &Value) -> Result<String> {
    let rows = size(c, &attr::get(c, matrix, "rows")?, "rows")?;
    let cols = size(c, &attr::get(c, matrix, "cols")?, "cols")?;
    let mut lines = Vec::with_capacity(rows);
    for i in 0..rows {
        let mut row = Vec::new();
        for j in 0..cols {
            let key = Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]);
            row.push(print(c, p, &slot::get_item(c, matrix, &key)?)?);
        }
        lines.push(row.join(" & "));
    }
    let env = setting(c, p, "mat_str")?;
    let env = if !super::slim_pr2_settings::nil(c, &env) { c.host.to_str(&env)? } else {
        let inline = c.string_value(&setting(c, p, "mode")?).as_deref() == Some("inline");
        (if inline { "smallmatrix" } else if cols <= 10 { "matrix" } else { "array" }).into()
    };
    Ok(layout::environment(&env, cols, &lines))
}
fn delimit(c: &Ctx<'_>, p: &Value, body: String) -> Result<String> {
    let left = setting(c, p, "mat_delim")?;
    if !c.truthy(&left)? { return Ok(body); }
    let dict = attr::get(c, p, "_delim_dict")?;
    let right = slot::get_item(c, &dict, &left)?;
    Ok(format!("\\left{}{body}\\right{}", c.host.to_str(&left)?, c.host.to_str(&right)?))
}
fn function_class(c: &Ctx<'_>, p: &Value, value: &Value) -> Result<String> {
    let name = c.host.to_str(&attr::get(c, value, "__name__")?)?;
    if let Some(tex) = layout::special_function_class(&name) {
        // Import/attribute failures are ignored here, as in the old binding.
        if let Ok(class) = c.host.module_value("sympy_bela.sympy", &name, Value::None) {
            let type_class = Value::Class("builtins.type".into());
            if c.host.instance_of(value, &type_class)? && c.host.instance_of(&class, &type_class)?
                && c.host.subclass_of(value, &class)?
            { return Ok(tex.into()); }
        }
    }
    Ok(symbols::function_name(&c.host.to_str(value)?, split_disabled(c, p)?))
}
fn object(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let printer = a.value(1);
    let value = a.value(2);
    let text = match name.as_str() {
        "list" | "tuple" => {
            let separator = separator(c, &printer)?;
            layout::container(&name, &print_all(c, &printer, &value)?, separator)
        }
        "dict" => {
            let keys = sorted(c, &attr::call(c, &value, "keys", vec![])?)?;
            let mut parts = Vec::new();
            for key in iter::items(c, &keys)? {
                let key_text = print(c, &printer, &key)?;
                let value = slot::get_item(c, &value, &key)?;
                parts.push(format!("{key_text} : {}", print(c, &printer, &value)?));
            }
            layout::container("dict", &parts, ",")
        }
        "set" | "frozenset" => {
            let items = sorted(c, &value)?;
            let separator = separator(c, &printer)?;
            layout::container("set", &print_all(c, &printer, &items)?, separator)
        }
        "bool" | "NoneType" => format!("\\text{{{}}}", c.host.to_str(&value)?),
        "int" | "mpz" | "mpq" | "fmpz" | "fmpq" => c.host.to_str(&value)?,
        "float" => {
            let class = c.host.module_value("sympy_bela.sympy", "Float", Value::None)?;
            let float = c.call_value(&class, vec![value])?;
            print(c, &printer, &float)?
        }
        "DiagramGrid" => {
            let latex = c.host.module_value("sympy_bela.printing.latex", "latex", Value::Builtin("latex"))?;
            let width = size(c, &attr::get(c, &value, "width")?, "width")?;
            let height = size(c, &attr::get(c, &value, "height")?, "height")?;
            layout::diagram_grid(width, height, |i, j| -> Result<Option<String>> {
                let key = Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]);
                let cell = slot::get_item(c, &value, &key)?;
                if !c.truthy(&cell)? { return Ok(None); }
                let printed = c.call_value(&latex, vec![cell])?;
                Ok(Some(match c.string_value(&printed) { Some(text) => text, None => c.host.to_str(&printed)? }))
            })?
        }
        "Poly" => poly(c, &printer, &value)?,
        "matrix_contents" => matrix_contents(c, &printer, &value)?,
        "MatrixBase" => delimit(c, &printer, matrix_contents(c, &printer, &value)?)?,
        "NDimArray" => print(c, &printer, &attr::call(c, &value, "as_immutable", vec![])?)?,
        "IntegerRing" => r"\mathbb{Z}".into(),
        "RationalField" => r"\mathbb{Q}".into(),
        "RealField" => r"\mathbb{R}".into(),
        "ComplexField" => r"\mathbb{C}".into(),
        "FiniteField" => format!("\\mathbb{{F}}_{{{}}}", c.host.to_str(&attr::get(c, &value, "mod")?)?),
        "PolynomialRing" | "FractionField" => {
            let domain = print(c, &printer, &attr::get(c, &value, "domain")?)?;
            let symbols = print_all(c, &printer, &attr::get(c, &value, "symbols")?)?;
            let (open, close) = if name == "PolynomialRing" { (r"\left[", r"\right]") } else { (r"\left(", r"\right)") };
            format!("{domain}{open}{}{close}", symbols.join(", "))
        }
        "FunctionClass" => function_class(c, &printer, &value)?,
        "UndefinedFunction" => symbols::function_name(&c.host.to_str(&value)?, split_disabled(c, &printer)?),
        _ => return Err(Error::InvalidArgument(format!("unknown LaTeX object method '{name}'")).into()),
    };
    Ok(Value::str(&text))
}
fn empty(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let text = match c.string_value(&value) { Some(text) => text, None => c.host.to_str(&value)? };
    Ok(Value::str(&format!("\\mathtt{{\\text{{{}}}}}", latex_escape(&text))))
}
pub static OBJECT: Op = Op::function("slim_pr2.latex.object", "sympy_bela._runtime.slim_pr2_latex_object", &[pos("name", Ty::Any), pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Any, object).borrow_objects();
pub static EMPTY: Op = Op::function("slim_pr2.latex.empty", "sympy_bela._runtime.slim_pr2_latex_empty", &[pos("expr", Ty::Any)], Ty::Any, empty).borrow_objects();
crate::register_ops!(OBJECT, EMPTY);

fn poly(c: &Ctx<'_>, printer: &Value, value: &Value) -> Result<String> {
    let class = c.host.class_of(value)?;
    let class = c.host.to_str(&attr::get(c, &class, "__name__")?)?;
    let gens = iter::items(c, &attr::get(c, value, "gens")?)?;
    let mut terms: Vec<String> = Vec::new();
    let input = attr::call(c, value, "terms", vec![])?;
    let input = iter::of(c, &input)?;
    let int_coeff = |coefficient: &Value, n: i64| {
        let expression = match coefficient {
            Value::Expr(e) => Some(e.clone()),
            Value::Foreign(_) if c.host.instance_of(coefficient, &Value::Class("sympy_bela.core.basic.Basic".into())).unwrap_or(false) => c.host.basic(c.core, coefficient).ok(),
            _ => None,
        };
        expression.is_some_and(|e| matches!(e.as_number(), Some(bela_core::Number::Integer(i)) if i.to_i64() == Some(n)))
    };
    while let Some(term) = next(c, &input)? {
        let monom = slot::get_item(c, &term, &Value::int(0))?;
        let coeff = slot::get_item(c, &term, &Value::int(1))?;
        let monom = iter::items(c, &monom)?.iter().map(|v| super::slim_pr2_settings::index_value(c, v)).collect::<Result<Vec<_>>>()?;
        let mut s_monom = String::new();
        for (i, &exponent) in monom.iter().enumerate() {
            if exponent == 1 {
                s_monom += &print(c, printer, &gens[i])?;
            } else if exponent > 0 {
                let power = c.host.binary_object("**", &gens[i], &Value::int(exponent))?
                    .ok_or_else(|| Error::Type("unsupported operand type(s) for **".into()))?;
                s_monom += &print(c, printer, &power)?;
            }
        }
        let s_coeff = if c.truthy(&attr::get(c, &coeff, "is_Add")?)? {
            let text = print(c, printer, &coeff)?;
            if s_monom.is_empty() { text } else { format!("\\left({text}\\right)") }
        } else {
            if !s_monom.is_empty() {
                if int_coeff(&coeff, 1) { terms.extend(["+".into(), s_monom]); continue; }
                if int_coeff(&coeff, -1) { terms.extend(["-".into(), s_monom]); continue; }
            }
            print(c, printer, &coeff)?
        };
        let s_term = if s_monom.is_empty() { s_coeff } else { format!("{s_coeff} {s_monom}") };
        match s_term.strip_prefix('-') {
            Some(rest) => terms.extend(["-".into(), rest.into()]),
            None => terms.extend(["+".into(), s_term]),
        }
    }
    if matches!(terms.first().map(String::as_str), Some("-" | "+")) {
        let modifier = terms.remove(0);
        if modifier == "-" { terms[0] = format!("-{}", terms[0]); }
    }
    let mut args = vec![terms.join(" ")];
    for generator in &gens { args.push(print(c, printer, generator)?); }
    args.push(format!("domain={}", print(c, printer, &attr::call(c, value, "get_domain", vec![])?)?));
    let args = args.join(", ");
    Ok(if symbols::is_accepted_function(&class) {
        format!("\\{class} {{\\left({args} \\right)}}")
    } else { format!("\\operatorname{{{class}}}{{\\left( {args} \\right)}}") })
}
