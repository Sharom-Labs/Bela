//! Derived printer settings and Unicode scope, independent of Python bindings.
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::latex::{Mode, settings as ls};
use bela_printing::pretty::symbology;

fn get(c: &Ctx<'_>, settings: &Value, key: &str) -> Result<Value> {
    plain(c, attr::call(c, settings, "get", vec![Value::str(key)])?)
}
/// A runtime `None` (from a call that keeps runtime objects) as `Value::None`,
/// so `is_none` tests see it.
pub fn plain(c: &Ctx<'_>, value: Value) -> Result<Value> {
    Ok(if c.host.same_object(&value, &Value::None) { Value::None } else { value })
}
fn set(c: &Ctx<'_>, settings: &Value, key: &str, value: Value) -> Result<()> {
    slot::set_item(c, settings, Value::str(key), value)
}
fn optional_string(c: &Ctx<'_>, value: &Value) -> Option<String> {
    c.string_value(value)
}

fn latex(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The adapter runs the Python-only base Printer initializer first.
    let printer = a.value(0);
    let settings = attr::get(c, &printer, "_settings")?;
    let mode = get(c, &settings, "mode")?;
    let mode_name = optional_string(c, &mode);
    if slot::contains(c, &settings, &Value::str("mode"))?
        && !mode_name.as_deref().is_some_and(|s| Mode::from_name(s).is_some())
    {
        return Err(Error::InvalidArgument(
            "'mode' must be one of 'inline', 'plain', 'equation' or 'equation*'".into(),
        ).into());
    }
    if get(c, &settings, "fold_short_frac")?.is_none() && mode_name.as_deref() == Some("inline") {
        set(c, &settings, "fold_short_frac", Value::Bool(true))?;
    }
    let mul = get(c, &settings, "mul_symbol")?;
    let name = optional_string(c, &mul);
    if !mul.is_none() && name.is_none() {
        // A lookup in the empty table still hashes the key. Do not skip it:
        // unhashable symbols fail before any mutation or strip callback.
        base::call_on_class(c, base::Base::Named("builtins", "dict"), "get",
            vec![Value::Dict(vec![]), mul.clone()], vec![])?;
        set(c, &settings, "mul_symbol_latex", mul.clone())?;
        let dot = if !c.truthy(&mul)? {
            true
        } else {
            let stripped = attr::call(c, &mul, "strip", vec![])?;
            let mut thin = false;
            for text in ["", " ", "\\", "\\,", "\\:", "\\;", "\\quad"] {
                if c.host.eq(&stripped, &Value::str(text))? {
                    thin = true;
                    break;
                }
            }
            thin
        };
        let numbers = if dot { Value::str(&ls::mul_symbol_latex_numbers(Some("dot"))) } else { mul };
        set(c, &settings, "mul_symbol_latex_numbers", numbers)?;
    } else {
        set(c, &settings, "mul_symbol_latex", Value::str(&ls::mul_symbol_latex(name.as_deref())))?;
        set(c, &settings, "mul_symbol_latex_numbers", Value::str(&ls::mul_symbol_latex_numbers(name.as_deref())))?;
    }
    attr::set(c, &printer, "_delim_dict", Value::Dict(vec![
        (Value::str("("), Value::str(")")),
        (Value::str("["), Value::str("]")),
    ]))?;
    let unit = get(c, &settings, "imaginary_unit")?;
    let name = optional_string(c, &unit);
    let derived = if unit.is_none() || name.is_some() {
        Value::str(&ls::imaginary_unit_latex(name.as_deref()))
    } else { unit };
    set(c, &settings, "imaginary_unit_latex", derived)?;
    let diff = get(c, &settings, "diff_operator")?;
    let name = optional_string(c, &diff);
    let derived = if diff.is_none() || name.is_some() {
        Value::str(&ls::diff_operator_latex(name.as_deref()))
    } else { diff };
    set(c, &settings, "diff_operator_latex", derived)?;
    Ok(Value::None)
}
fn pretty(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let settings = attr::get(c, &a.value(0), "_settings")?;
    let unit = get(c, &settings, "imaginary_unit")?;
    let Some(text) = optional_string(c, &unit) else {
        return Err(Error::Type(format!("'imaginary_unit' must a string, not {}", c.host.to_str(&unit)?)).into());
    };
    if text != "i" && text != "j" {
        return Err(Error::InvalidArgument(format!("'imaginary_unit' must be either 'i' or 'j', not '{text}'")).into());
    }
    Ok(Value::None)
}
fn use_unicode(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let settings = attr::get(c, &a.value(0), "_settings")?;
    Ok(Value::Bool(c.truthy(&get(c, &settings, "use_unicode")?)? || symbology::use_unicode()))
}
fn doprint(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let printer = a.value(0);
    let settings = attr::get(c, &printer, "_settings")?;
    let flag = get(c, &settings, "use_unicode")?;
    let previous = if flag.is_none() {
        symbology::use_unicode()
    } else {
        symbology::set_use_unicode(c.truthy(&flag)?)
    };
    let result = attr::call(c, &printer, "doprint", vec![a.value(1)]);
    symbology::set_use_unicode(previous);
    result
}

pub static LATEX: Op = Op::function("slim_pr2.settings.latex", "sympy_bela._runtime.slim_pr2_settings_latex", &[pos("printer", Ty::Any)], Ty::Any, latex);
pub static PRETTY: Op = Op::function("slim_pr2.settings.pretty", "sympy_bela._runtime.slim_pr2_settings_pretty", &[pos("printer", Ty::Any)], Ty::Any, pretty);
pub static UNICODE: Op = Op::function("slim_pr2.settings.use_unicode", "sympy_bela._runtime.slim_pr2_settings_use_unicode", &[pos("printer", Ty::Any)], Ty::Any, use_unicode);
pub static DOPRINT: Op = Op::function("slim_pr2.settings.doprint", "sympy_bela._runtime.slim_pr2_settings_doprint", &[pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Any, doprint);
crate::register_ops!(LATEX, PRETTY, UNICODE, DOPRINT);

pub fn order(c: &Ctx<'_>, value: &Value) -> Result<bela_core::display::PrintOrder> {
    let name = if super::slim_pr2_settings::nil(c, &value) { None } else { Some(c.string(value, "order")?) };
    bela_core::display::PrintOrder::from_name(name.as_deref()).ok_or_else(|| Error::InvalidArgument(format!(
        "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {name:?}"
    )).into())
}
fn entries(c: &Ctx<'_>, settings: &Value) -> Result<Value> {
    let items = base::call_on_class(c, base::Base::Named("builtins", "dict"), "items", vec![settings.clone()], vec![])?;
    crate::object::iter::of(c, &items)
}
fn next_entry(c: &Ctx<'_>, iterator: &Value) -> Result<Option<(Value, Value)>> {
    let item = match iterator {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
        _ => c.host.next_object(iterator)?,
    };
    item.map(|item| Ok((slot::get_item(c, &item, &Value::int(0))?, plain(c, slot::get_item(c, &item, &Value::int(1))?)?))).transpose()
}
pub fn pretty_resolved(c: &Ctx<'_>, settings: &Value) -> Result<bela_printing::pretty::PrettySettings> {
    let mut out = bela_printing::pretty::PrettySettings::default();
    let iterator = entries(c, settings)?;
    while let Some((key, value)) = next_entry(c, &iterator)? {
        match c.string(&key, "setting")?.as_str() {
            "order" => out.order = order(c, &value)?,
            "full_prec" => out.full_prec = if c.host.instance_of(&value, &Value::Class("builtins.bool".into()))? { Some(c.truthy(&value)?) } else { None },
            "use_unicode" => out.use_unicode = if super::slim_pr2_settings::nil(c, &value) { None } else { Some(c.truthy(&value)?) },
            "wrap_line" => out.wrap_line = c.truthy(&value)?,
            "num_columns" => out.num_columns = if super::slim_pr2_settings::nil(c, &value) { None } else { Some(index_value(c, &value)?) },
            "use_unicode_sqrt_char" => out.use_unicode_sqrt_char = c.truthy(&value)?,
            "root_notation" => out.root_notation = c.truthy(&value)?,
            "mat_symbol_style" => out.mat_symbol_bold = c.string_value(&value).as_deref() == Some("bold"),
            "imaginary_unit" => out.imaginary_unit_j = c.string_value(&value).as_deref() == Some("j"),
            "perm_cyclic" => out.perm_cyclic = c.truthy(&value)?,
            _ => {}
        }
    }
    Ok(out)
}
// PyFloat_AsDouble (PyO3's f64 extraction), not float(value): the latter
// also accepts text/bytes and has different errors for non-numeric objects.
fn real_number(c: &Ctx<'_>, value: &Value) -> Result<f64> {
    if matches!(value, Value::Float(_) | Value::Int(_) | Value::Bool(_) | Value::Expr(_))
        || c.host.has_class_member(value, "__float__")?
        || c.host.has_class_member(value, "__index__")?
    { return c.host.float(value); }
    Err(Error::Type(format!("must be real number, not {}", c.host.type_name(value))).into())
}
pub fn latex_resolved(c: &Ctx<'_>, settings: &Value) -> Result<bela_printing::latex::LatexSettings> {
    let mut out = bela_printing::latex::LatexSettings::default();
    let mut fold_short = None;
    let iterator = entries(c, settings)?;
    while let Some((key, value)) = next_entry(c, &iterator)? {
        let Some(key) = c.string_value(&key) else { continue; };
        // The old adapter deliberately evaluated every value, even unknown keys.
        let truthy = c.truthy(&value)?;
        match key.as_str() {
            "order" if !super::slim_pr2_settings::nil(c, &value) => out.order = order(c, &value)?,
            "full_prec" => out.full_prec = truthy,
            "fold_frac_powers" => out.fold_frac_powers = truthy,
            "fold_func_brackets" => out.fold_func_brackets = truthy,
            "fold_short_frac" => fold_short = (!super::slim_pr2_settings::nil(c, &value)).then_some(truthy),
            "inv_trig_style" => out.inv_trig_style = ls::inv_trig_style(c.string_value(&value).as_deref()),
            "itex" => out.itex = truthy,
            "ln_notation" => out.ln_notation = truthy,
            "long_frac_ratio" if !super::slim_pr2_settings::nil(c, &value) => out.long_frac_ratio = Some(real_number(c, &value)?),
            "mat_delim" => out.mat_delim = if truthy { c.host.to_str(&value)? } else { String::new() },
            "mat_str" if !super::slim_pr2_settings::nil(c, &value) => out.mat_str = Some(c.host.to_str(&value)?),
            "mode" => out.mode = c.string_value(&value).and_then(|s| Mode::from_name(&s)).unwrap_or_default(),
            "mul_symbol_latex" => out.mul_symbol = c.host.to_str(&value)?,
            "mul_symbol_latex_numbers" => out.mul_symbol_numbers = c.host.to_str(&value)?,
            "symbol_names" if truthy => {
                let symbols = entries(c, &value)?;
                while let Some((symbol, name)) = next_entry(c, &symbols)? {
                    let expression = match &symbol {
                        Value::Expr(e) => Some(e.clone()),
                        Value::Foreign(_) if c.host.instance_of(&symbol, &Value::Class("sympy_bela.core.basic.Basic".into()))? => c.host.basic(c.core, &symbol).ok(),
                        _ => None,
                    };
                    if let Some(expression) = expression { out.symbol_names.push((expression, c.host.to_str(&name)?)); }
                }
            }
            "root_notation" => out.root_notation = truthy,
            "mat_symbol_style" => out.mat_symbol_style = c.host.to_str(&value)?,
            "imaginary_unit_latex" => out.imaginary_unit = c.host.to_str(&value)?,
            "gothic_re_im" => out.gothic_re_im = truthy,
            "decimal_separator" => out.decimal_separator = ls::decimal_separator(c.string_value(&value).as_deref()),
            "perm_cyclic" => out.perm_cyclic = truthy,
            "parenthesize_super" => out.parenthesize_super = truthy,
            "min" if !super::slim_pr2_settings::nil(c, &value) => out.min_fixed = Some(index_value(c, &value)?),
            "max" if !super::slim_pr2_settings::nil(c, &value) => out.max_fixed = Some(index_value(c, &value)?),
            "diff_operator_latex" => out.diff_operator = c.host.to_str(&value)?,
            "adjoint_style" => out.adjoint_style = ls::adjoint_style_latex(&c.host.to_str(&value)?),
            "disable_split_super_sub" => out.disable_split_super_sub = truthy,
            _ => {}
        }
    }
    out.fold_short_frac = fold_short.unwrap_or(false);
    Ok(out)
}

/// Scalar extraction inside a method body (no argument-name prefix).
pub fn index_value(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    c.host.index_integer(value)?.to_i64().ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
pub fn size_value(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    use num_traits::ToPrimitive;
    let n = c.host.index_integer(value)?.to_big();
    n.to_usize().ok_or_else(|| Error::Overflow(if n < num_bigint::BigInt::from(0u8) {
        "can't convert negative int to unsigned".into()
    } else { "int too big to convert".into() }).into())
}
/// `None`, given natively or as a borrowed runtime object.
pub fn nil(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
