//! `PrettyPrinter(settings).doprint(expr)` and the MathML printers'
//! natively: SymPy's settings (`Printer.__init__`'s check of unknown
//! settings, `PrettyPrinter.__init__`'s of `imaginary_unit`), the
//! engine's printers, and `stringPict.render` with the host's terminal
//! width and global `wrap_line` ([`Host::terminal_width`],
//! [`Host::global_wrap_line`]).
//!
//! [`Host::terminal_width`]: crate::Host::terminal_width
//! [`Host::global_wrap_line`]: crate::Host::global_wrap_line
mod native_code;

#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Context, Error};
use bela_printing::mathml::MathmlError;
use bela_printing::mathml::MathmlPrinter;
use bela_printing::mathml::MathmlSettings;
use bela_printing::mathml::MulSymbol;
use bela_printing::pretty::PrettyError;
use bela_printing::pretty::PrettyPrinter;
use bela_printing::pretty::PrettySettings;
use bela_printing::pretty::Render;
use bela_printing::pretty::symbology;

use super::{opt_int, opt_str, order, printed, truth, type_error};
use crate::context::Host;
use crate::error::{NativeError, Result};
use crate::value::Value;

/// `PrettyPrinter(settings)`'s settings, with `wrap_line` as `render`
/// reads it (only `False` turns wrapping off).
fn pretty_settings<H: Host + ?Sized>(
    host: &H,
    settings: &[(String, Value)],
) -> Result<(PrettySettings, bool)> {
    let mut s = PrettySettings::default();
    let mut wrap = true;
    let mut imaginary_unit = Value::str("i");
    for (k, v) in settings {
        match k.as_str() {
            "order" => s.order = order(v)?,
            "full_prec" => {
                s.full_prec = match v {
                    Value::Bool(b) => Some(*b),
                    _ => None,
                }
            }
            "use_unicode" => s.use_unicode = if v.is_none() { None } else { Some(truth(v)?) },
            "wrap_line" => {
                s.wrap_line = truth(v)?;
                wrap = !matches!(v, Value::Bool(false));
            }
            "num_columns" => s.num_columns = opt_int(k, v)?,
            "use_unicode_sqrt_char" => s.use_unicode_sqrt_char = truth(v)?,
            "root_notation" => s.root_notation = truth(v)?,
            "mat_symbol_style" => s.mat_symbol_bold = matches!(v, Value::Str(m) if &**m == "bold"),
            "imaginary_unit" => imaginary_unit = v.clone(),
            "perm_cyclic" => s.perm_cyclic = truth(v)?,
            _ => return Err(type_error(format!("Unknown setting '{k}'."))),
        }
    }
    match &imaginary_unit {
        Value::Str(u) if &**u == "i" || &**u == "j" => s.imaginary_unit_j = &**u == "j",
        Value::Str(u) => {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "'imaginary_unit' must be either 'i' or 'j', not '{u}'"
            ))));
        }
        v => {
            return Err(type_error(format!(
                "'imaginary_unit' must a string, not {}",
                host.to_str(v)?
            )));
        }
    }
    Ok((s, wrap))
}

/// The error a pretty printer reported.
fn pretty_error(e: PrettyError) -> NativeError {
    NativeError::Core(match e {
        PrettyError::NotImplemented(m) => Error::NotImplemented(m),
        PrettyError::Value(m) => Error::InvalidArgument(m),
        PrettyError::Evaluation(e) => e,
    })
}

/// `PrettyPrinter(settings).doprint(expr)` as `pretty` runs it: with the
/// global Unicode flag set to the `use_unicode` setting (if given) for
/// the call, then `render` of the picture.
pub fn doprint_pretty<H: Host + ?Sized>(
    host: &H,
    c: &Context,
    settings: &[(String, Value)],
    expr: &Value,
) -> Result<Value> {
    let (s, wrap) = pretty_settings(host, settings)?;
    let relation = super::asymptotic_relation(expr);
    let obj = match expr {
        _ if relation.is_some() => None,
        Value::Expr(_) => None,
        Value::Payload(__n16_payload_0)
            if bela_native_poly_values::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_poly_values::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            None
        }
        v => Some(
            super::values::py_obj(c, v)?
                .ok_or_else(|| super::unsupported("this printed object"))?,
        ),
    };
    let e = match (&obj, expr) {
        (None, Value::Expr(_)) => Some(printed(c, expr)?),
        _ => None,
    };
    let given = s.use_unicode;
    let columns = s.num_columns;
    let prev = given.map(symbology::set_use_unicode);
    let r = (|| {
        let mut p = PrettyPrinter::new(s);
        let pict = match (relation, &e, &obj, expr) {
            (Some(relation), _, _, _) => pretty_relation(&mut p, relation),
            (_, _, _, Value::Payload(__n16_payload_0))
                if bela_native_poly_values::models::transport::GROEBNER
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let g = bela_native_poly_values::models::transport::GROEBNER
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                groebner(&mut p, c, g)?
            }
            (_, Some(e), _, _) => p.doprint(e),
            (_, None, Some(o), _) => bela_printing::pyobj::pretty(&mut p, c, o)
                .ok_or_else(|| super::unsupported("this printed object"))?,
            (_, None, None, _) => unreachable!("an expression or an object"),
        };
        if let Some(err) = p.take_error() {
            return Err(pretty_error(err));
        }
        let wrap = host.global_wrap_line()?.unwrap_or(wrap);
        if !wrap {
            return Ok(pict.joined());
        }
        let columns = match columns {
            Some(n) => n,
            None => host.terminal_width()?,
        };
        Ok(pict.render(Render {
            wrap,
            columns,
            unicode: given == Some(true) || symbology::use_unicode(),
        }))
    })();
    if let Some(prev) = prev {
        symbology::set_use_unicode(prev);
    }
    Ok(Value::str(&r?))
}

/// `MathMLPrinterBase(settings)`'s settings.
fn mathml_settings<H: Host + ?Sized>(
    host: &H,
    settings: &[(String, Value)],
) -> Result<MathmlSettings> {
    let mut s = MathmlSettings::default();
    for (k, v) in settings {
        match k.as_str() {
            "order" => {
                s.old_order = matches!(v, Value::Str(o) if &**o == "old");
                s.order = order(v)?;
            }
            "fold_frac_powers" => s.fold_frac_powers = truth(v)?,
            "fold_short_frac" => s.fold_short_frac = truth(v)?,
            "ln_notation" => s.ln_notation = truth(v)?,
            "mat_delim" => s.mat_delim = opt_str(k, v)?.unwrap_or_else(|| "(".into()),
            "mat_symbol_style" => s.mat_symbol_bold = matches!(v, Value::Str(m) if &**m == "bold"),
            "mul_symbol" => {
                s.mul_symbol = match v {
                    Value::None => MulSymbol::Invisible,
                    Value::Str(m) => MulSymbol::Str(m.to_string()),
                    _ => MulSymbol::Invalid,
                }
            }
            "root_notation" => s.root_notation = truth(v)?,
            "mul_symbol_mathml_numbers" => s.mul_symbol_numbers = host.to_str(v)?,
            "disable_split_super_sub" => s.disable_split_super_sub = truth(v)?,
            // Read by SymPy's printers but without effect on the output.
            "encoding" | "fold_func_brackets" | "inv_trig_style" | "long_frac_ratio"
            | "symbol_names" => {}
            _ => return Err(type_error(format!("Unknown setting '{k}'."))),
        }
    }
    Ok(s)
}

/// `MathML{Content,Presentation}Printer(settings).doprint(expr)`.
pub fn doprint_mathml<H: Host + ?Sized>(
    host: &H,
    c: &Context,
    presentation: bool,
    settings: &[(String, Value)],
    expr: &Value,
) -> Result<Value> {
    let s = mathml_settings(host, settings)?;
    let mut p = MathmlPrinter::new(presentation, s);
    let text = match expr {
        Value::Expr(e) => p.doprint(e),
        // A Python object: the content printer's `_print_list`/`_print_int`.
        _ if presentation => {
            return Err(super::unsupported("presentation MathML of this object"));
        }
        v => {
            let o = super::values::py_obj(c, v)?
                .ok_or_else(|| super::unsupported("this printed object"))?;
            bela_printing::pyobj::mathml_content(&mut p, &o)
                .map_err(|m| NativeError::Core(Error::Attribute(m)))?
        }
    };
    match p.take_error() {
        Some(MathmlError::Value(m)) => Err(NativeError::Core(Error::InvalidArgument(m))),
        Some(MathmlError::Type(m)) => Err(type_error(m)),
        None => Ok(Value::str(&text)),
    }
}

/// `PrettyPrinter._print_GroebnerBasis`: `GroebnerBasis([exprs], gens,
/// domain=K, order=o)`, each expression an `Add` printed in the basis's
/// order.
fn groebner(
    p: &mut PrettyPrinter<'_>,
    c: &Context,
    g: &crate::value::GroebnerValue,
) -> Result<bela_printing::pretty::Pict> {
    use bela_core::display::settings::PrintOrder;
    use bela_printing::pretty::Pict;
    use bela_printing::pretty::seq_layout;
    let unicode = p.unicode();
    let order = bela_core::order::MonomialOrder::from_name(g.g.order.name())
        .map_or(PrintOrder::Default, |o| PrintOrder::Monomial(o, false));
    let mut sub = PrettyPrinter::new(PrettySettings {
        order,
        use_unicode: Some(unicode),
        ..p.settings().clone()
    });
    let exprs: Vec<Pict> =
        g.g.basis
            .iter()
            .map(|f| sub.print_at(&c.poly_as_expr(f), 0, false))
            .collect();
    if let Some(err) = sub.take_error() {
        return Err(pretty_error(err));
    }
    let mut forms = vec![seq_layout(&exprs, Some("["), Some("]"), ", ", false)];
    for x in &g.g.gens {
        forms.push(p.print_at(x, 0, false));
    }
    // `_print_IntegerRing`, `_print_RationalField`, ...
    use bela_polys::domain::Dom;
    let domain = match (&g.g.dom, unicode) {
        (Dom::ZZ, true) => "\u{2124}".to_string(),
        (Dom::QQ, true) => "\u{211a}".to_string(),
        (Dom::ZZ | Dom::QQ, false) => g.g.dom.name(),
        _ => {
            return Err(super::unsupported(
                "pretty printing a GroebnerBasis over this domain",
            ));
        }
    };
    let domain = Pict::atom(&domain);
    forms.push(Pict::laid_atom(Pict::atom("domain=").right1(&domain)));
    let o = Pict::atom(g.g.order.name());
    forms.push(Pict::laid_atom(Pict::atom("order=").right1(&o)));
    let s = seq_layout(&forms, Some("("), Some(")"), ", ", false);
    Ok(Pict::laid_atom(s.left1("GroebnerBasis")))
}

fn pretty_relation(
    p: &mut PrettyPrinter<'_>,
    relation: &bela_native_calculus::ops::asymptotic_relations::AsymptoticRelation,
) -> bela_printing::pretty::Pict {
    use bela_native_calculus::ops::asymptotic_relations::Notation;
    use bela_printing::pretty::Pict;
    match relation.notation() {
        Notation::Infix(a, token, _, b) => {
            let (a, b) = (p.print_at(a, 0, false), p.print_at(b, 0, false));
            Pict::laid_atom(a.right(&[format!(" {token} ").as_str().into(), (&b).into()]))
        }
        Notation::BigO(a, b) => {
            let (a, b) = (p.print_at(a, 0, false), p.print_at(b, 0, false));
            let b = Pict::laid_atom(b.parens_of("(", ")"));
            Pict::laid_atom(a.right(&[" = O".into(), (&b).into()]))
        }
    }
}

pub static NATIVE_PRETTY: crate::op::Op = crate::op::Op::function(
    "native.pretty",
    "sympy_bela.ext.native.pretty",
    &[crate::op::pos("expr", crate::op::Ty::Basic)],
    crate::op::Ty::Str,
    |c, a| {
        let value = a.value(0);
        if super::asymptotic_relation(&value).is_some() {
            return doprint_pretty(
                c.host,
                c.core,
                &[("use_unicode".into(), Value::Bool(true))],
                &value,
            );
        }
        let e = a.expr(c, 0)?;
        bela_printing::pretty::to_native_pretty(&e)
            .map(|text| crate::Value::str(&text))
            .map_err(pretty_error)
    },
);

crate::register_ops! { NATIVE_PRETTY, NATIVE_PRINT, NATIVE_TO_LATEX, NATIVE_TO_PYTHON }

/// The shared print operation renders text. Only the Python method writes
/// to a display stream; callers of the shared operation own the string.
pub static NATIVE_PRINT: crate::op::Op = crate::op::Op::function(
    "native.print",
    "sympy_bela.Expression.print",
    &[
        crate::op::posonly("expression", crate::op::Ty::Expr),
        crate::op::opt("form", crate::op::Ty::Str, crate::op::Lit::Str("unicode")),
    ],
    crate::op::Ty::Str,
    |c, a| {
        let e = a.expr(c, 0)?;
        let form = c.string(&a.value(1), "form")?;
        let text = match form.as_str() {
            "unicode" => bela_printing::native::unicode(&e),
            "pretty" if bela_printing::native::display_is_large(&e) => {
                bela_printing::native::abbreviated_pretty(&e)
            }
            "pretty" => bela_printing::pretty::to_native_pretty(&e).map_err(pretty_error)?,
            "code" => native_code::repr(c, &e)?,
            "latex" => native_latex(&e)?,
            "ascii" => bela_printing::to_str_checked(&e)?,
            "mathml" => bela_printing::mathml::to_mathml(&e, true),
            _ => return Err(bela_core::Error::InvalidArgument(format!(
                "unknown print form {form:?}; valid choices: unicode, pretty, latex, code, ascii, mathml"
            )).into()),
        };
        Ok(Value::str(&text))
    },
);

pub static NATIVE_TO_LATEX: crate::op::Op = crate::op::Op::function(
    "native.to_latex",
    "sympy_bela.Expression.to_latex",
    &[crate::op::posonly("expression", crate::op::Ty::Expr)],
    crate::op::Ty::Str,
    |c, a| {
        let value = a.value(0);
        if let Some(relation) = super::asymptotic_relation(&value) {
            return super::latex_relation(relation, Default::default());
        }
        Ok(Value::str(&native_latex(&a.expr(c, 0)?)?))
    },
);

pub static NATIVE_TO_PYTHON: crate::op::Op = crate::op::Op::function(
    "native.to_python",
    "sympy_bela.Expression.to_python",
    &[crate::op::posonly("expression", crate::op::Ty::Expr)],
    crate::op::Ty::Str,
    |c, a| {
        Ok(crate::Value::str(&native_code::to_python(
            c,
            &a.expr(c, 0)?,
        )?))
    },
)
.source_documentation(Some(
    "Readable Python source using the native names in scope.",
));

fn native_latex(e: &bela_core::Expr) -> Result<String> {
    let mut printer = bela_printing::latex::LatexPrinter::new_native(Default::default());
    let tex = printer.doprint(e);
    match printer.take_error() {
        Some(error) => Err(bela_core::Error::Unsupported(error).into()),
        None => Ok(tex),
    }
}
