//! `sympy.printing`'s functions: `latex`, `sstr`, `sstrrepr`, `srepr`,
//! `pretty`, `pretty_print`, `print_latex`, `mathml`, and the code
//! printers (`ccode`, `cxxcode`, `fcode`, `rust_code`, `octave_code`,
//! `julia_code`, `glsl_code`, `maple_code`, `mathematica_code`, `jscode`,
//! `rcode`, `pycode`, `print_ccode`, `print_fcode`).
//!
//! Each is SymPy's `PrinterClass(settings).doprint(expr[, assign_to])`:
//! the kernels pick the printer as SymPy's function does (the C and C++
//! `standard`, MathML's `printer`) and hand the settings bag to the
//! host's printer ([`Host::doprint`]: the Python printer classes, which
//! subclasses and objects' print methods customize; natively the
//! engine's printers with the settings read here).
//!
//! [`Host::doprint`]: crate::Host::doprint

use bela_core::display::settings::PrintOrder;
use bela_core::display::settings::StrSettings;
use bela_core::{Context, Error, Expr, Number, Special};
use bela_native_calculus::ops::asymptotic_relations::{AsymptoticRelation, Notation, RELATION};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_printing::latex::LatexPrinter;
use bela_printing::latex::LatexSettings;
use bela_printing::latex::Mode;
use bela_printing::latex::settings as ls;

mod integer_rows;
pub mod pretty;
pub mod values;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

const LATEX_PRINTER: &str = "sympy.printing.latex.LatexPrinter";
const STR_PRINTER: &str = "sympy.printing.str.StrPrinter";
const STR_REPR_PRINTER: &str = "sympy.printing.str.StrReprPrinter";
const REPR_PRINTER: &str = "sympy.printing.repr.ReprPrinter";
const PRETTY_PRINTER: &str = "sympy.printing.pretty.pretty.PrettyPrinter";
const MATHML_BASE: &str = "sympy.printing.mathml.MathMLPrinterBase";
const MATHML_CONTENT: &str = "sympy.printing.mathml.MathMLContentPrinter";
const MATHML_PRESENTATION: &str = "sympy.printing.mathml.MathMLPresentationPrinter";

macro_rules! print_function {
    ($id:ident, $name:literal, $sympy:literal, $printer:expr, $kernel:ident) => {
        pub static $id: Op = Op::function(
            $name,
            $sympy,
            &[pos("expr", Ty::Any), varkw("settings")],
            Ty::Str,
            $kernel,
        )
        .print_function($printer);
    };
}

print_function!(
    LATEX,
    "latex",
    "sympy.printing.latex.latex",
    LATEX_PRINTER,
    latex
);
print_function!(SSTR, "sstr", "sympy.printing.str.sstr", STR_PRINTER, sstr);
print_function!(
    SSTRREPR,
    "sstrrepr",
    "sympy.printing.str.sstrrepr",
    STR_REPR_PRINTER,
    sstrrepr
);
print_function!(
    SREPR,
    "srepr",
    "sympy.printing.repr.srepr",
    REPR_PRINTER,
    srepr
);
print_function!(
    PRETTY,
    "pretty",
    "sympy.printing.pretty.pretty.pretty",
    PRETTY_PRINTER,
    pretty
);

pub static MATHML: Op = Op::function(
    "mathml",
    "sympy.printing.mathml.mathml",
    &[
        pos("expr", Ty::Any),
        opt("printer", Ty::Any, Lit::Str("content")),
        varkw("settings"),
    ],
    Ty::Str,
    mathml,
)
.print_function(MATHML_BASE);

pub static PRETTY_PRINT: Op = Op::function(
    "pretty_print",
    "sympy.printing.pretty.pretty.pretty_print",
    &[pos("expr", Ty::Any), varkw("kwargs")],
    Ty::Any,
    pretty_print,
);

pub static PRINT_LATEX: Op = Op::function(
    "print_latex",
    "sympy.printing.latex.print_latex",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Any,
    print_latex,
);

pub static CCODE: Op = Op::function(
    "ccode",
    "sympy.printing.codeprinter.ccode",
    &[
        pos("expr", Ty::Any),
        opt("assign_to", Ty::Any, Lit::None),
        opt("standard", Ty::Any, Lit::Str("c99")),
        varkw("settings"),
    ],
    Ty::Str,
    ccode,
);

pub static CXXCODE: Op = Op::function(
    "cxxcode",
    "sympy.printing.codeprinter.cxxcode",
    &[
        pos("expr", Ty::Any),
        opt("assign_to", Ty::Any, Lit::None),
        opt("standard", Ty::Any, Lit::Str("c++11")),
        varkw("settings"),
    ],
    Ty::Str,
    cxxcode,
);

pub static PRINT_CCODE: Op = Op::function(
    "print_ccode",
    "sympy.printing.codeprinter.print_ccode",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Any,
    print_ccode,
);

pub static PRINT_FCODE: Op = Op::function(
    "print_fcode",
    "sympy.printing.codeprinter.print_fcode",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Any,
    print_fcode,
);

macro_rules! code_printer {
    ($id:ident, $name:literal, $sympy:literal, $printer:literal, $kernel:ident) => {
        pub static $id: Op = Op::function(
            $name,
            $sympy,
            &[
                pos("expr", Ty::Any),
                opt("assign_to", Ty::Any, Lit::None),
                varkw("settings"),
            ],
            Ty::Str,
            $kernel,
        );

        fn $kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            doprint(ctx, $printer, &a.value(0), Some(&a.value(1)), &a.varkw)
        }
    };
}

code_printer!(
    FCODE,
    "fcode",
    "sympy.printing.codeprinter.fcode",
    "sympy.printing.fortran.FCodePrinter",
    fcode
);
code_printer!(
    RUST_CODE,
    "rust_code",
    "sympy.printing.codeprinter.rust_code",
    "sympy.printing.rust.RustCodePrinter",
    rust_code
);
code_printer!(
    OCTAVE_CODE,
    "octave_code",
    "sympy.printing.octave.octave_code",
    "sympy.printing.octave.OctaveCodePrinter",
    octave_code
);
code_printer!(
    JULIA_CODE,
    "julia_code",
    "sympy.printing.julia.julia_code",
    "sympy.printing.julia.JuliaCodePrinter",
    julia_code
);
code_printer!(
    GLSL_CODE,
    "glsl_code",
    "sympy.printing.glsl.glsl_code",
    "sympy.printing.glsl.GLSLPrinter",
    glsl_code
);
code_printer!(
    MAPLE_CODE,
    "maple_code",
    "sympy.printing.maple.maple_code",
    "sympy.printing.maple.MapleCodePrinter",
    maple_code
);
code_printer!(
    JSCODE,
    "jscode",
    "sympy.printing.jscode.jscode",
    "sympy.printing.jscode.JavascriptCodePrinter",
    jscode
);
code_printer!(
    RCODE,
    "rcode",
    "sympy.printing.rcode.rcode",
    "sympy.printing.rcode.RCodePrinter",
    rcode
);

pub static MATHEMATICA_CODE: Op = Op::function(
    "mathematica_code",
    "sympy.printing.mathematica.mathematica_code",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Str,
    mathematica_code,
);

pub static PYCODE: Op = Op::function(
    "pycode",
    "sympy.printing.pycode.pycode",
    &[pos("expr", Ty::Any), varkw("settings")],
    Ty::Str,
    pycode,
);

/// `printer_class(settings).doprint(expr[, assign_to])` by the host.
fn doprint(
    ctx: &Ctx<'_>,
    printer: &str,
    expr: &Value,
    assign_to: Option<&Value>,
    settings: &[(String, Value)],
) -> Result<Value> {
    ctx.host
        .doprint(ctx.core, printer, settings, expr, assign_to)
}

fn latex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(ctx, LATEX_PRINTER, &a.value(0), None, &a.varkw)
}

fn sstr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(ctx, STR_PRINTER, &a.value(0), None, &a.varkw)
}

fn sstrrepr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(ctx, STR_REPR_PRINTER, &a.value(0), None, &a.varkw)
}

fn srepr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(ctx, REPR_PRINTER, &a.value(0), None, &a.varkw)
}

fn pretty(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(ctx, PRETTY_PRINTER, &a.value(0), None, &a.varkw)
}

/// `mathml(expr, printer='content', **settings)`.
fn mathml(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = a.value(1);
    let presentation = match ctx.string_value(&p) {
        Some(s) => s == "presentation",
        None => ctx.host.eq(&p, &Value::str("presentation"))?,
    };
    let printer = if presentation {
        MATHML_PRESENTATION
    } else {
        MATHML_CONTENT
    };
    doprint(ctx, printer, &a.value(0), None, &a.varkw)
}

/// `print(text)`.
fn print_value(ctx: &Ctx<'_>, v: Value) -> Result<Value> {
    let text = ctx.host.to_str(&v)?;
    ctx.host.print_line(&text)?;
    Ok(Value::None)
}

/// `pretty_print(expr, **kwargs)`: `print(pretty(expr, **kwargs))`.
fn pretty_print(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    print_value(ctx, pretty(ctx, a)?)
}

/// `print_latex(expr, **settings)`: `print(latex(expr, **settings))`.
fn print_latex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    print_value(ctx, latex(ctx, a)?)
}

/// `standard.lower()` (an `AttributeError` for a non-string).
fn standard(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    match ctx.string_value(v) {
        Some(s) => Ok(s.to_lowercase()),
        None => Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'lower'",
            ctx.host.type_name(v)
        )))),
    }
}

/// `ccode(expr, assign_to=None, standard='c99', **settings)`.
fn ccode(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let printer = match standard(ctx, &a.value(2))?.as_str() {
        "c89" => "sympy.printing.c.C89CodePrinter",
        "c99" => "sympy.printing.c.C99CodePrinter",
        "c11" => "sympy.printing.c.C11CodePrinter",
        s => return Err(NativeError::Core(Error::Key(s.to_string()))),
    };
    doprint(ctx, printer, &a.value(0), Some(&a.value(1)), &a.varkw)
}

/// `cxxcode(expr, assign_to=None, standard='c++11', **settings)`.
fn cxxcode(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let printer = match standard(ctx, &a.value(2))?.as_str() {
        "c++98" => "sympy.printing.cxx.CXX98CodePrinter",
        "c++11" => "sympy.printing.cxx.CXX11CodePrinter",
        "c++17" => "sympy.printing.cxx.CXX17CodePrinter",
        s => return Err(NativeError::Core(Error::Key(s.to_string()))),
    };
    doprint(ctx, printer, &a.value(0), Some(&a.value(1)), &a.varkw)
}

/// `print_ccode(expr, **settings)`: `print(ccode(expr, **settings))`.
fn print_ccode(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (positional, keywords) = (vec![a.value(0)], a.varkw.clone());
    let args = crate::bind::bind(&CCODE, positional, keywords)?;
    print_value(ctx, ccode(ctx, &args)?)
}

/// `print_fcode(expr, **settings)`: `print(fcode(expr, **settings))`.
fn print_fcode(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (positional, keywords) = (vec![a.value(0)], a.varkw.clone());
    let args = crate::bind::bind(&FCODE, positional, keywords)?;
    print_value(ctx, fcode(ctx, &args)?)
}

/// `mathematica_code(expr, **settings)`.
fn mathematica_code(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(
        ctx,
        "sympy.printing.mathematica.MCodePrinter",
        &a.value(0),
        None,
        &a.varkw,
    )
}

/// `pycode(expr, **settings)`.
fn pycode(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    doprint(
        ctx,
        "sympy.printing.pycode.PythonCodePrinter",
        &a.value(0),
        None,
        &a.varkw,
    )
}

// The native printers.

fn type_error(m: String) -> NativeError {
    NativeError::Core(Error::Type(m))
}

fn unsupported(what: &str) -> NativeError {
    NativeError::Core(Error::Unsupported(format!("{what} through the native API")))
}

/// The engine's code printing function of a printer class, with the
/// settings it adds (`standard`, MathML's `printer`).
fn code_function(printer: &str) -> Option<(&'static str, Option<(&'static str, &'static str)>)> {
    let class = printer.rsplit('.').next().unwrap_or(printer);
    Some(match class {
        "C89CodePrinter" => ("ccode", Some(("standard", "c89"))),
        "C99CodePrinter" => ("ccode", Some(("standard", "c99"))),
        "C11CodePrinter" => ("ccode", Some(("standard", "c11"))),
        "CXX98CodePrinter" => ("cxxcode", Some(("standard", "c++98"))),
        "CXX11CodePrinter" => ("cxxcode", Some(("standard", "c++11"))),
        "CXX17CodePrinter" => ("cxxcode", Some(("standard", "c++17"))),
        "FCodePrinter" => ("fcode", None),
        "RustCodePrinter" => ("rust_code", None),
        "OctaveCodePrinter" => ("octave_code", None),
        "JuliaCodePrinter" => ("julia_code", None),
        "GLSLPrinter" => ("glsl_code", None),
        "MapleCodePrinter" => ("maple_code", None),
        "JavascriptCodePrinter" => ("jscode", None),
        "RCodePrinter" => ("rcode", None),
        "MCodePrinter" => ("mathematica_code", None),
        "PythonCodePrinter" => ("pycode", None),
        "PrettyPrinter" => ("pretty", None),
        "MathMLContentPrinter" => ("mathml", Some(("printer", "content"))),
        "MathMLPresentationPrinter" => ("mathml", Some(("printer", "presentation"))),
        _ => return None,
    })
}

/// A setting's value as [`bela_api`]'s conventions write it: a
/// string as the symbol of that name, a bool as `true`/`false`, a dict as
/// the `Tuple` of its pairs, a list, tuple or set as a `Tuple`.
pub fn setting_expr(c: &Context, v: &Value) -> Result<Expr> {
    Ok(match v {
        Value::Bool(b) => c.special(if *b { Special::True } else { Special::False }),
        Value::Int(i) => c.integer(i.clone()),
        Value::Float(x) => c.float(*x),
        Value::Str(s) => c.symbol(s),
        Value::Expr(e) => e.clone(),
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => {
            let items = xs
                .iter()
                .map(|x| setting_expr(c, x))
                .collect::<Result<Vec<_>>>()?;
            c.tuple(&items)?
        }
        Value::Dict(kv) => {
            let items = kv
                .iter()
                .map(|(k, x)| Ok(c.tuple(&[setting_expr(c, k)?, setting_expr(c, x)?])?))
                .collect::<Result<Vec<_>>>()?;
            c.tuple(&items)?
        }
        _ => return Err(unsupported("a printer setting of this kind")),
    })
}

/// The expression a native printer prints.
fn printed(c: &Context, v: &Value) -> Result<Expr> {
    if let Some(g) = bela_native_poly_values::models::transport::groebner(&(v)) {
        return bela_native_poly_values::models::groebner_format::printed_node(c, g);
    }
    crate::context::native_sympify(c, v)
}

fn asymptotic_relation(value: &Value) -> Option<&AsymptoticRelation> {
    RELATION.get(value)
}

fn latex_relation(relation: &AsymptoticRelation, settings: LatexSettings) -> Result<Value> {
    let mut p = LatexPrinter::new(settings);
    let text = match relation.notation() {
        Notation::Infix(a, _, token, b) => format!("{} {token} {}", p.print(a), p.print(b)),
        Notation::BigO(a, b) => format!(r"{} = O\left({}\right)", p.print(a), p.print(b)),
    };
    if let Some(err) = p.take_error() {
        return Err(Error::InvalidArgument(err).into());
    }
    Ok(Value::str(&bela_printing::latex::wrap_mode(
        p.settings(),
        &text,
    )))
}

/// [`crate::Host::doprint`] natively: the engine's printers.
pub fn native_doprint<H: crate::context::Host + ?Sized>(
    host: &H,
    c: &Context,
    printer: &str,
    settings: &[(String, Value)],
    expr: &Value,
    assign_to: Option<&Value>,
) -> Result<Value> {
    let assign_to = assign_to.filter(|v| !v.is_none());
    if let Some(relation) = asymptotic_relation(expr) {
        match printer {
            LATEX_PRINTER => return latex_relation(relation, latex_settings(c, settings)?),
            STR_PRINTER | STR_REPR_PRINTER => {
                str_settings(settings)?;
                return Ok(Value::str(&expr.py_str()?));
            }
            _ => {} // Pretty uses its normal baseline alignment and wrapping.
        }
    }
    if matches!(printer, STR_PRINTER | STR_REPR_PRINTER)
        && let Some((num, den, domain)) = dense_fraction(host, expr)?
    {
        str_settings(settings)?;
        return Ok(Value::str(&dense_fraction_text(&num, &den, &domain)?));
    }
    // Domain-element carriers print as their existing scalar wrappers do.
    // This is a leaf projection, not a new mathematical printer.
    if matches!(printer, STR_PRINTER | STR_REPR_PRINTER)
        && let Some(element) = bela_native_poly_values::models::transport::elem(&(expr))
    {
        str_settings(settings)?;
        return Ok(Value::str(
            &bela_native_poly_values::models::element_format::sstr(&element.dom, &element.coef)?,
        ));
    }
    // Python's containers and scalars print as SymPy's printers print
    // them (`_print_list`, `_print_dict`, `emptyPrinter`, ...).
    let container = !(match &(expr) {
        Value::Expr(_) => true,
        Value::Payload(__n16_payload_0)
            if bela_native_poly_values::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_poly_values::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    });
    match printer {
        LATEX_PRINTER if container => {
            let s = latex_settings(c, settings)?;
            let o = values::py_obj(c, expr)?.ok_or_else(|| unsupported("this printed object"))?;
            return match bela_printing::pyobj::latex(c, &o, s) {
                Ok(Some(t)) => Ok(Value::str(&t)),
                Ok(None) => Err(unsupported("this printed object")),
                Err(msg) => Err(NativeError::Core(Error::InvalidArgument(msg))),
            };
        }
        STR_PRINTER | STR_REPR_PRINTER if container => {
            let mut s = str_settings(settings)?;
            s.str_repr = printer == STR_REPR_PRINTER;
            if let Some(text) = integer_rows::format(expr, &s) {
                return Ok(Value::str(&text));
            }
            let o = values::py_obj(c, expr)?.ok_or_else(|| unsupported("this printed object"))?;
            return bela_printing::pyobj::sstr(c, &o, s)?
                .map(|t| Value::str(&t))
                .ok_or_else(|| unsupported("this printed object"));
        }
        LATEX_PRINTER => {
            let s = latex_settings(c, settings)?;
            let e = printed(c, expr)?;
            let mut p = LatexPrinter::new(s);
            let text = p.doprint(&e);
            // The `ValueError` printing raised (SymPy's message).
            if let Some(msg) = p.take_error() {
                return Err(NativeError::Core(Error::InvalidArgument(msg)));
            }
            return Ok(Value::str(&text));
        }
        STR_PRINTER | STR_REPR_PRINTER => {
            let mut s = str_settings(settings)?;
            s.str_repr = printer == STR_REPR_PRINTER;
            let e = printed(c, expr)?;
            if let Some(text) = bela_core::display::str::atom_text(&e, &s, 1) {
                return Ok(Value::str(&text));
            }
            let mut p = bela_core::display::str::StrPrinter::new(s);
            // The errors SymPy's printing raises (`Invalid NaN comparison`).
            return Ok(Value::str(&p.print_checked_at(&e, 0, false)?));
        }
        REPR_PRINTER => {
            for (k, v) in settings {
                let default = match k.as_str() {
                    "order" => v.is_none(),
                    "perm_cyclic" => matches!(v, Value::Bool(true)),
                    _ => return Err(type_error(format!("Unknown setting '{k}'."))),
                };
                if !default {
                    return Err(unsupported("srepr with non-default settings"));
                }
            }
            if container {
                let o =
                    values::py_obj(c, expr)?.ok_or_else(|| unsupported("this printed object"))?;
                return Ok(Value::str(&bela_printing::pyobj::srepr(&o)));
            }
            let e = printed(c, expr)?;
            return Ok(Value::str(&bela_core::display::srepr(&e)));
        }
        PRETTY_PRINTER => return pretty::doprint_pretty(host, c, settings, expr),
        MATHML_CONTENT | MATHML_PRESENTATION => {
            return pretty::doprint_mathml(host, c, printer == MATHML_PRESENTATION, settings, expr);
        }
        _ => {}
    }
    let class = match printer {
        "sympy.printing.lambdarepr.LambdaPrinter" => {
            Some((bela_code_printing::code::Class::Lambda, "lambdarepr"))
        }
        "sympy.printing.pytorch.TorchPrinter" => {
            Some((bela_code_printing::code::Class::Torch, "torch_code"))
        }
        "sympy.printing.tensorflow.TensorflowPrinter" => Some((
            bela_code_printing::code::Class::Tensorflow,
            "tensorflow_code",
        )),
        _ => None,
    };
    let (func, extra) = if let Some((_, name)) = class {
        (name, None)
    } else {
        code_function(printer).ok_or_else(|| unsupported(&format!("the printer {printer}")))?
    };
    let tensor = matches!(
        class,
        Some((
            bela_code_printing::code::Class::Torch | bela_code_printing::code::Class::Tensorflow,
            _
        ))
    );
    let mut pairs: Vec<(&str, Expr)> = settings
        .iter()
        .filter(|(k, v)| {
            !(v.is_none()
                && (matches!(k.as_str(), "tensorflow_version" | "torch_version")
                    || (tensor && matches!(k.as_str(), "strict" | "order"))))
        })
        .map(|(k, v)| {
            let value = if printer == "sympy.printing.pytorch.TorchPrinter" && k == "dtype" {
                c.symbol(&host.to_str(v)?)
            } else if tensor
                && matches!(
                    k.as_str(),
                    "requires_grad"
                        | "human"
                        | "inline"
                        | "fully_qualified_modules"
                        | "allow_unknown_functions"
                        | "error_on_reserved"
                        | "contract"
                        | "strict"
                )
            {
                c.special(if host.truthy(v)? {
                    Special::True
                } else {
                    Special::False
                })
            } else {
                setting_expr(c, v)?
            };
            Ok((k.as_str(), value))
        })
        .collect::<Result<_>>()?;
    if let Some((k, v)) = extra {
        pairs.push((k, c.symbol(v)));
    }
    let item = values::code_item(c, expr, assign_to.is_some())?;
    let lhs = assign_to.map(|v| values::assign_item(c, v)).transpose()?;
    if let Some((
        class @ (bela_code_printing::code::Class::Torch
        | bela_code_printing::code::Class::Tensorflow),
        _,
    )) = class
    {
        let (code, state, human) =
            bela_code_printing::code::api::class_item_output(class, &item, lhs.as_ref(), &pairs)?;
        return Ok(if human {
            Value::str(&code)
        } else {
            Value::Tuple(vec![
                Value::Set(
                    state
                        .number_symbols
                        .into_iter()
                        .map(|(s, v)| Value::Tuple(vec![Value::Expr(s), Value::Expr(v)]))
                        .collect(),
                ),
                Value::Set(state.not_supported.into_iter().map(Value::Expr).collect()),
                Value::str(&code),
            ])
        });
    }
    let printed = if let Some((class, _)) = class {
        bela_code_printing::code::api::class_item(class, &item, lhs.as_ref(), &pairs)
    } else {
        bela_code_printing::code::api::code_item(func, &item, lhs.as_ref(), &pairs)
    };
    let s = printed.map_err(|err| {
        // `Printer.__init__` refuses a setting the printer lacks.
        let prefix = format!("{func}() got an unexpected keyword argument '");
        match &err {
            Error::Type(m) if m.starts_with(&prefix) => {
                let k = m[prefix.len()..].trim_end_matches('\'');
                type_error(format!("Unknown setting '{k}'."))
            }
            _ => NativeError::Core(err),
        }
    })?;
    Ok(Value::str(&s))
}

fn opt_str(k: &str, v: &Value) -> Result<Option<String>> {
    match v {
        Value::None => Ok(None),
        Value::Str(s) => Ok(Some(s.to_string())),
        _ => Err(unsupported(&format!("the setting {k} as a non-string"))),
    }
}

fn truth(v: &Value) -> Result<bool> {
    crate::context::native_truthy(v)
}

fn opt_int(k: &str, v: &Value) -> Result<Option<i64>> {
    match v {
        Value::None => Ok(None),
        Value::Int(i) => i
            .to_i64()
            .map(Some)
            .ok_or_else(|| unsupported(&format!("the setting {k} out of range"))),
        _ => Err(unsupported(&format!("the setting {k} as a non-integer"))),
    }
}

fn order(v: &Value) -> Result<PrintOrder> {
    let name = opt_str("order", v)?;
    PrintOrder::from_name(name.as_deref()).ok_or_else(|| {
        NativeError::Core(Error::InvalidArgument(format!(
            "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{}'",
            name.unwrap_or_default()
        )))
    })
}

/// `StrPrinter(settings)`'s settings.
fn str_settings(settings: &[(String, Value)]) -> Result<StrSettings> {
    let mut s = StrSettings::default();
    for (k, v) in settings {
        match k.as_str() {
            "order" => s.order = order(v)?,
            "full_prec" => {
                s.full_prec = match v {
                    Value::Str(a) if &**a == "auto" => None,
                    v => Some(truth(v)?),
                }
            }
            "sympy_integers" => s.sympy_integers = truth(v)?,
            "abbrev" => s.abbrev = truth(v)?,
            "perm_cyclic" => s.perm_cyclic = truth(v)?,
            "min" => s.min_fixed = opt_int(k, v)?,
            "max" => s.max_fixed = opt_int(k, v)?,
            "dps" => s.dps = opt_int(k, v)?,
            _ => return Err(type_error(format!("Unknown setting '{k}'."))),
        }
    }
    Ok(s)
}

/// `LatexPrinter(settings)`'s settings, as its `__init__` derives them.
fn latex_settings(c: &Context, settings: &[(String, Value)]) -> Result<LatexSettings> {
    let mut s = LatexSettings::default();
    let get = |k: &str| settings.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v);
    let mut fold_short_frac = None;
    for (k, v) in settings {
        match k.as_str() {
            "full_prec" => s.full_prec = truth(v)?,
            "fold_frac_powers" => s.fold_frac_powers = truth(v)?,
            "fold_func_brackets" => s.fold_func_brackets = truth(v)?,
            "fold_short_frac" => fold_short_frac = if v.is_none() { None } else { Some(truth(v)?) },
            "inv_trig_style" => s.inv_trig_style = ls::inv_trig_style(opt_str(k, v)?.as_deref()),
            "itex" => s.itex = truth(v)?,
            "ln_notation" => s.ln_notation = truth(v)?,
            "long_frac_ratio" => {
                s.long_frac_ratio = match v {
                    Value::None => None,
                    Value::Int(i) => Some(i.to_f64()),
                    Value::Float(x) => Some(*x),
                    Value::Expr(e) => match e.as_number() {
                        Some(n) => Some(Number::to_f64(n)),
                        None => return Err(unsupported("a symbolic long_frac_ratio")),
                    },
                    _ => return Err(unsupported("this long_frac_ratio")),
                }
            }
            "mat_delim" => s.mat_delim = opt_str(k, v)?.unwrap_or_default(),
            "mat_str" => s.mat_str = opt_str(k, v)?,
            "mode" => {
                s.mode = opt_str(k, v)
                    .ok()
                    .flatten()
                    .and_then(|m| Mode::from_name(&m))
                    .ok_or_else(|| {
                        NativeError::Core(Error::InvalidArgument(
                            "'mode' must be one of 'inline', 'plain', 'equation' or 'equation*'"
                                .into(),
                        ))
                    })?
            }
            "mul_symbol" => {
                let name = opt_str(k, v)?;
                s.mul_symbol = ls::mul_symbol_latex(name.as_deref());
                s.mul_symbol_numbers = ls::mul_symbol_latex_numbers(name.as_deref());
            }
            "order" => s.order = order(v)?,
            "symbol_names" => {
                let Value::Dict(kv) = v else {
                    return Err(unsupported("symbol_names that is not a dict"));
                };
                s.symbol_names = kv
                    .iter()
                    .map(|(k, n)| {
                        Ok((
                            printed(c, k)?,
                            opt_str("symbol_names", n)?.unwrap_or_default(),
                        ))
                    })
                    .collect::<Result<_>>()?;
            }
            "root_notation" => s.root_notation = truth(v)?,
            "mat_symbol_style" => s.mat_symbol_style = opt_str(k, v)?.unwrap_or_default(),
            "imaginary_unit" => {
                s.imaginary_unit = ls::imaginary_unit_latex(opt_str(k, v)?.as_deref())
            }
            "gothic_re_im" => s.gothic_re_im = truth(v)?,
            "decimal_separator" => {
                s.decimal_separator = ls::decimal_separator(opt_str(k, v)?.as_deref())
            }
            "perm_cyclic" => s.perm_cyclic = truth(v)?,
            "parenthesize_super" => s.parenthesize_super = truth(v)?,
            "min" => s.min_fixed = opt_int(k, v)?,
            "max" => s.max_fixed = opt_int(k, v)?,
            "diff_operator" => s.diff_operator = ls::diff_operator_latex(opt_str(k, v)?.as_deref()),
            "adjoint_style" => {
                s.adjoint_style = ls::adjoint_style_latex(&opt_str(k, v)?.unwrap_or_default())
            }
            "disable_split_super_sub" => s.disable_split_super_sub = truth(v)?,
            _ => return Err(type_error(format!("Unknown setting '{k}'."))),
        }
    }
    let inline = matches!(get("mode"), Some(Value::Str(m)) if &**m == "inline");
    s.fold_short_frac = fold_short_frac.unwrap_or(inline);
    Ok(s)
}

/// Dense fraction data also has a C representation: an element of an old
/// local ring or fraction field. The polynomial symbols do not affect a
/// DMF's coefficient-list representation.
fn dense_fraction<H: crate::Host + ?Sized>(
    host: &H,
    value: &Value,
) -> Result<
    Option<(
        bela_polys::densebasic::Dmp,
        bela_polys::densebasic::Dmp,
        bela_polys::domain::Dom,
    )>,
> {
    use bela_polys::{agca::AgcaRing, domain::Coef};
    if let Some(e) = bela_native_poly_values::models::transport::elem(&(value))
        && let (Some(AgcaRing::Local(r) | AgcaRing::Frac(r)), Coef::Frac(f)) =
            (e.dom.agca(), &e.coef)
    {
        return Ok(Some((
            f.numer.to_dense(),
            f.denom.to_dense(),
            r.dom.clone(),
        )));
    }
    host.dense_fraction(value)
}

pub use crate::dense_fraction_format::dense_fraction_text;
use crate::dense_fraction_format::{dense_plain, dense_value};

/// StrPrinter prints DMF(num, den, dom), whereas DMF.__repr__ prints
/// DMF((num, den), dom). In particular rational list entries use str,
/// not their MPQ(...) repr. Preserve printer callbacks for all three fields.
pub static STR_DMF: Op = Op::method(
    "StrPrinter._print_DMF",
    "sympy.printing.str.StrPrinter._print_DMF",
    "StrPrinter",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Str,
    |ctx, a| {
        let printer = a.value(0);
        let value = a.value(1);
        let (num, den, domain) =
            dense_fraction(ctx.host, &value)?.ok_or_else(|| unsupported("printing DMF data"))?;
        let fields = [
            dense_value(&num, &domain),
            dense_value(&den, &domain),
            Value::Domain(domain),
        ];
        if ctx.host.default_fraction_printer(&printer, &value)? {
            let parts = fields.iter().map(dense_plain).collect::<Result<Vec<_>>>()?;
            return Ok(Value::str(&format!(
                "DMF({}, {}, {})",
                parts[0], parts[1], parts[2]
            )));
        }
        let parts = fields
            .iter()
            .map(|field| {
                if printer.is_none() {
                    return Err(bela_core::Error::Attribute(
                        "'NoneType' object has no attribute '_print'".into(),
                    )
                    .into());
                }
                let printed =
                    ctx.host
                        .call_method(&printer, "_print", vec![field.clone()], vec![])?;
                ctx.host.to_str(&printed)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::str(&format!(
            "DMF({}, {}, {})",
            parts[0], parts[1], parts[2]
        )))
    },
);

// prep-N8: immutable native-only default; adapters keep their existing overrides.
pub(super) fn runtime_doprint(
    host: &dyn crate::Host,
    core: &Context,
    printer: &str,
    settings: &[(String, Value)],
    value: &Value,
    assign_to: Option<&Value>,
) -> Result<Value> {
    native_doprint(
        &host::PrintHost(host),
        core,
        printer,
        settings,
        value,
        assign_to,
    )
}

mod host;
