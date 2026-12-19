//! The text printers of [`super::api::code`] beyond the code printers:
//! `pretty(e, use_unicode=True, wrap_line=True, num_columns=80)`,
//! `mathml(e, printer="content")` and `smtlib_code(e, auto_assert=True,
//! auto_declare=True, precision=None)` (a `Tuple` is SymPy's list of
//! expressions; the type tables and `log_warn` take Python objects), and
//! `multiline_latex(lhs, rhs, terms_per_line=1, environment="align*",
//! use_dots=False)` with `rhs` the expression and `lhs` the `assign_to`.
//!
//! `pretty` draws in Unicode by default (as SymPy does on a UTF-8
//! terminal) and cuts lines at 80 columns (a non-terminal's width); it
//! sets the process-wide Unicode flag of the pretty printer for the call.

use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::kwargs::Kwargs;
use bela_printing::mathml::to_mathml;
use bela_printing::pretty::{PrettyPrinter, PrettySettings, Render, symbology};

/// The text printers' names.
pub const NAMES: &[&str] = &["mathml", "multiline_latex", "pretty", "smtlib_code"];

/// `func(e, **settings)` for a name of [`NAMES`]; None for another name.
pub fn print(
    func: &str,
    e: &Expr,
    assign_to: Option<&Expr>,
    kw: &mut Kwargs<'_>,
) -> Option<Result<String>> {
    if !NAMES.contains(&func) {
        return None;
    }
    if func == "multiline_latex" {
        return Some(multiline(e, assign_to, kw));
    }
    if assign_to.is_some() {
        return Some(Err(Error::Type(format!(
            "{func}() got an unexpected keyword argument 'assign_to'"
        ))));
    }
    Some(match func {
        "pretty" => pretty(e, kw),
        "smtlib_code" => smtlib(e, kw),
        _ => mathml(e, kw),
    })
}

fn pretty(e: &Expr, kw: &mut Kwargs<'_>) -> Result<String> {
    let unicode = kw.bool("use_unicode", true)?;
    let wrap = kw.bool("wrap_line", true)?;
    let columns = kw.int("num_columns", 80)?;
    let mut s = PrettySettings {
        use_unicode: Some(unicode),
        wrap_line: wrap,
        num_columns: Some(columns),
        ..PrettySettings::default()
    };
    s.root_notation = kw.bool("root_notation", s.root_notation)?;
    s.use_unicode_sqrt_char = kw.bool("use_unicode_sqrt_char", s.use_unicode_sqrt_char)?;
    let prev = symbology::set_use_unicode(unicode);
    let _restore = crate::unwind::OnDrop(move || {
        symbology::set_use_unicode(prev);
    });
    let mut p = PrettyPrinter::new(s);
    let pict = p.doprint(e);
    Ok(pict.render(Render {
        wrap,
        columns,
        unicode,
    }))
}

fn mathml(e: &Expr, kw: &mut Kwargs<'_>) -> Result<String> {
    // SymPy prints content MathML for any printer but "presentation".
    let presentation = kw.string("printer", "content")? == "presentation";
    Ok(to_mathml(e, presentation))
}

/// `smtlib_code`'s host without Python: warnings are dropped (SymPy's
/// default `log_warn`).
struct QuietHost;

impl bela_printing::smtlib::SmtHost for QuietHost {
    fn warn(&mut self, _msg: &str) {}
}

fn smtlib(e: &Expr, kw: &mut Kwargs<'_>) -> Result<String> {
    use crate::expr::{Compound, Node};
    use bela_printing::smtlib::{SmtError, SmtOptions, SmtlibSettings, smtlib_code};
    let exprs = match e.node() {
        Node::Compound(Compound::Tuple, xs) => xs.to_vec(),
        _ => vec![e.clone()],
    };
    let auto_assert = kw.bool("auto_assert", true)?;
    let auto_declare = kw.bool("auto_declare", true)?;
    let mut settings = SmtlibSettings::new(&e.context());
    // `if precision: settings['precision'] = precision`
    let precision = kw.int("precision", 0)?;
    if precision != 0 {
        settings.precision = Some(precision);
    }
    for name in [
        "symbol_table",
        "known_types",
        "known_constants",
        "known_functions",
        "prefix_expressions",
        "suffix_expressions",
        "log_warn",
    ] {
        if kw.opt_expr(name).is_some() {
            return Err(Error::Unsupported(format!(
                "smtlib_code's {name} (Python objects)"
            )));
        }
    }
    let opts = SmtOptions {
        auto_assert,
        auto_declare,
        settings,
        symbol_table: Default::default(),
        prefix: vec![],
        suffix: vec![],
    };
    smtlib_code(&exprs, opts, None, &mut QuietHost).map_err(|err| match err {
        SmtError::ValueError(m) => Error::InvalidArgument(m),
        SmtError::TypeError(m) => Error::Type(m),
        other => Error::Unsupported(format!("smtlib_code: {other:?}")),
    })
}

/// `multiline_latex(lhs, rhs, ...)` with the default LaTeX settings.
fn multiline(rhs: &Expr, lhs: Option<&Expr>, kw: &mut Kwargs<'_>) -> Result<String> {
    use bela_printing::latex::{LatexPrinter, LatexSettings, multiline::multiline_latex};
    let Some(lhs) = lhs else {
        return Err(Error::Type(
            "multiline_latex() missing 1 required positional argument: 'rhs'".into(),
        ));
    };
    let terms_per_line = kw.int("terms_per_line", 1)?;
    let environment = kw.string("environment", "align*")?;
    let use_dots = kw.bool("use_dots", false)?;
    if let Some(k) = kw.unread().first() {
        return Err(Error::Unsupported(format!(
            "multiline_latex with the LaTeX setting {k}"
        )));
    }
    let mut p = LatexPrinter::new(LatexSettings::default());
    multiline_latex(lhs, rhs, terms_per_line, &environment, use_dots, &mut |x| {
        let s = p.doprint(x);
        match p.take_error() {
            Some(m) => Err(Error::InvalidArgument(m)),
            None => Ok(s),
        }
    })
}
