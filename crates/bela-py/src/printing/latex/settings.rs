//! `LatexPrinter.__init__` (the derived settings) and the settings of the
//! Rust LaTeX printer, read from a printer's `_settings`.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyString};
use bela_printing::latex::LatexSettings;
use bela_printing::latex::Mode;
use bela_printing::latex::settings as ls;

use super::super::native::{native_expr, parse_order};

/// Whether `k` is `symbol_names` and `v` a dict of native expressions to
/// strings, which a copy of it compares as.
fn plain_symbol_names(k: &Bound<'_, PyAny>, v: &Bound<'_, PyAny>) -> bool {
    v.is_exact_instance_of::<PyDict>()
        && k.cast::<PyString>()
            .is_ok_and(|k| k.to_str().is_ok_and(|k| k == "symbol_names"))
        && v.cast::<PyDict>().is_ok_and(|d| {
            d.iter().all(|(sym, name)| {
                name.is_exact_instance_of::<PyString>() && native_expr(&sym).is_some()
            })
        })
}

/// Whether a setting's value is a plain immutable value (or a plain
/// `symbol_names` dict), so a copy of the settings compares as they are.
fn plain_value(k: &Bound<'_, PyAny>, v: &Bound<'_, PyAny>) -> bool {
    v.is_none()
        || v.is_exact_instance_of::<PyString>()
        || v.is_exact_instance_of::<PyBool>()
        || v.is_exact_instance_of::<PyInt>()
        || v.is_exact_instance_of::<PyFloat>()
        || plain_symbol_names(k, v)
}

/// Whether `settings` holds only [`plain_value`]s, each equal to and of
/// the same type as `seen`'s.
fn same_settings(seen: &Bound<'_, PyDict>, settings: &Bound<'_, PyDict>) -> PyResult<bool> {
    if seen.len() != settings.len() {
        return Ok(false);
    }
    for (k, v) in settings.iter() {
        let Some(w) = seen.get_item(&k)? else {
            return Ok(false);
        };
        // `seen` was validated when cached. Shared immutable defaults need
        // no repeated type/value classification. A dict (`symbol_names`)
        // can change in place and is deliberately remembered as a copy.
        if w.is(&v) && !v.is_instance_of::<PyDict>() {
            continue;
        }
        if !plain_value(&k, &v) {
            return Ok(false);
        }
        if !(w.get_type().is(v.get_type()) && w.eq(&v)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

thread_local! {
    /// The settings dict last converted (a copy) and its conversion.
    static LAST: std::cell::RefCell<Option<(Py<PyDict>, std::rc::Rc<LatexSettings>)>> =
        const { std::cell::RefCell::new(None) };
}

/// [`latex_settings`], reused while a printer's settings equal the last
/// ones converted: every `latex()` call builds a new printer with the same
/// settings. The `symbol_names` dict is remembered as a copy; settings
/// holding other values than plain immutable ones are converted every time.
pub(crate) fn latex_settings_memo(
    settings: &Bound<'_, PyDict>,
) -> PyResult<std::rc::Rc<LatexSettings>> {
    let py = settings.py();
    let last = LAST.with(|l| {
        l.borrow()
            .as_ref()
            .map(|(seen, s)| (seen.clone_ref(py), s.clone()))
    });
    if let Some((seen, s)) = last
        && same_settings(seen.bind(py), settings)?
    {
        return Ok(s);
    }
    let s = std::rc::Rc::new(latex_settings(settings)?);
    if settings.iter().all(|(k, v)| plain_value(&k, &v)) {
        let seen = settings.copy()?;
        if let Some(names) = settings.get_item("symbol_names")? {
            seen.set_item("symbol_names", names.cast::<PyDict>()?.copy()?)?;
        }
        LAST.with(|l| *l.borrow_mut() = Some((seen.unbind(), s.clone())));
    }
    Ok(s)
}

/// The Rust printer's settings from a printer's `_settings`.
pub(crate) fn latex_settings(settings: &Bound<'_, PyDict>) -> PyResult<LatexSettings> {
    let mut s = LatexSettings::default();
    let mut fold_short = None;
    for (k, v) in settings.iter() {
        let Ok(k) = k.extract::<String>() else {
            continue;
        };
        let truthy = v.is_truthy()?;
        match k.as_str() {
            "order" if !v.is_none() => s.order = parse_order(&v)?,
            "full_prec" => s.full_prec = truthy,
            "fold_frac_powers" => s.fold_frac_powers = truthy,
            "fold_func_brackets" => s.fold_func_brackets = truthy,
            "fold_short_frac" => fold_short = (!v.is_none()).then_some(truthy),
            "inv_trig_style" => s.inv_trig_style = ls::inv_trig_style(opt_str(&v).as_deref()),
            "itex" => s.itex = truthy,
            "ln_notation" => s.ln_notation = truthy,
            "long_frac_ratio" if !v.is_none() => s.long_frac_ratio = Some(v.extract()?),
            "mat_delim" => s.mat_delim = if truthy { text(&v)? } else { String::new() },
            "mat_str" if !v.is_none() => s.mat_str = Some(text(&v)?),
            "mode" => {
                s.mode = opt_str(&v)
                    .and_then(|m| Mode::from_name(&m))
                    .unwrap_or_default()
            }
            "mul_symbol_latex" => s.mul_symbol = text(&v)?,
            "mul_symbol_latex_numbers" => s.mul_symbol_numbers = text(&v)?,
            "symbol_names" if truthy => {
                let d = v.cast::<PyDict>()?;
                for (sym, name) in d.iter() {
                    if let Some(e) = native_expr(&sym) {
                        s.symbol_names.push((e, text(&name)?));
                    }
                }
            }
            "root_notation" => s.root_notation = truthy,
            "mat_symbol_style" => s.mat_symbol_style = text(&v)?,
            "imaginary_unit_latex" => s.imaginary_unit = text(&v)?,
            "gothic_re_im" => s.gothic_re_im = truthy,
            "decimal_separator" => {
                s.decimal_separator = ls::decimal_separator(opt_str(&v).as_deref())
            }
            "perm_cyclic" => s.perm_cyclic = truthy,
            "parenthesize_super" => s.parenthesize_super = truthy,
            "min" if !v.is_none() => s.min_fixed = Some(v.extract()?),
            "max" if !v.is_none() => s.max_fixed = Some(v.extract()?),
            "diff_operator_latex" => s.diff_operator = text(&v)?,
            "adjoint_style" => s.adjoint_style = ls::adjoint_style_latex(&text(&v)?),
            "disable_split_super_sub" => s.disable_split_super_sub = truthy,
            _ => {}
        }
    }
    s.fold_short_frac = fold_short.unwrap_or(false);
    Ok(s)
}

/// A setting as an optional string (None or a non-string is None).
fn opt_str(v: &Bound<'_, PyAny>) -> Option<String> {
    let s = v.cast::<PyString>().ok()?;
    if v.is_exact_instance_of::<PyString>()
        && let Ok(text) = s.to_str()
    {
        return Some(text.to_owned());
    }
    Some(s.to_string())
}

/// The value of a setting as text (`str(v)`).
fn text(v: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(v.str()?.to_string())
}
