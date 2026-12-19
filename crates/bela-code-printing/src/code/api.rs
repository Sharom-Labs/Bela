//! SymPy's code-printing functions by name, without bindings:
//! `code(c, "ccode", e, Some(&y), &[("standard", c89)])` is SymPy's
//! `ccode(e, assign_to=y, standard="c89")`. This is the surface of
//! foreign bindings (the C API's `bela_code`); the Python printer
//! classes build their printers from their instances' settings instead.
//!
//! Keyword values follow [`crate::api`]'s conventions: booleans are
//! `true`/`false` (or 1/0), strings are symbols named by the string,
//! numbers are integers, a dict (`user_functions`) is a `Tuple` of
//! `(name, value)` pairs and a set (`dereference`) a `Tuple`.

use super::classes::Family;
use super::settings::Known;
use super::{Class, CodePrinter, Item, PrintError, defaults};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};
use crate::kwargs::Kwargs;
use crate::number::Number;

/// The functions [`code`] prints with, sorted: the code printers and
/// the text printers of [`super::text`].
pub const NAMES: &[&str] = &[
    "ccode",
    "cxxcode",
    "fcode",
    "glsl_code",
    "jscode",
    "julia_code",
    "maple_code",
    "mathematica_code",
    "mathml",
    "multiline_latex",
    "octave_code",
    "pretty",
    "pycode",
    "rcode",
    "rust_code",
    "smtlib_code",
];

/// `CodePrinter._default_settings`.
const BASE_SETTINGS: &[&str] = &[
    "order",
    "full_prec",
    "error_on_reserved",
    "reserved_word_suffix",
    "human",
    "inline",
    "allow_unknown_functions",
    "strict",
];

/// The type tables C's and Fortran's `__init__` pop from the settings.
const C_TABLES: &[&str] = &[
    "type_aliases",
    "type_mappings",
    "type_headers",
    "type_macros",
    "type_func_suffixes",
    "type_literal_suffixes",
    "type_math_macro_suffixes",
    "math_macros",
];
const FORTRAN_TABLES: &[&str] = &["type_aliases", "type_mappings"];

/// The settings a printer of `class` accepts (its `_default_settings`
/// and what its `__init__` pops).
fn known_settings(class: Class) -> Vec<&'static str> {
    if class == Class::PyPrinter {
        return vec!["order", "perm_cyclic"];
    }
    let mut v = BASE_SETTINGS.to_vec();
    match class.family() {
        Family::Python => v.extend([
            "user_functions",
            "precision",
            "fully_qualified_modules",
            "contract",
            "standard",
        ]),
        Family::C => {
            v.extend(["precision", "user_functions", "contract", "dereference"]);
            v.extend(C_TABLES);
        }
        Family::Fortran => {
            v.extend([
                "precision",
                "user_functions",
                "source_format",
                "contract",
                "standard",
                "name_mangling",
            ]);
            v.extend(FORTRAN_TABLES);
        }
        _ => v.extend(super::default_settings(class).into_iter().map(|(k, _)| k)),
    }
    match class {
        Class::Torch => v.extend(["requires_grad", "dtype", "torch_version"]),
        Class::Tensorflow => v.push("tensorflow_version"),
        _ => {}
    }
    v
}

/// The printer class of `func` (with C's and C++'s `standard`).
fn class_of(func: &str, kw: &mut Kwargs<'_>) -> Result<Class> {
    let bad = |std: &str| Error::InvalidArgument(format!("unknown standard {std:?} of {func}"));
    Ok(match func {
        "ccode" => {
            let std = kw.string("standard", "c99")?.to_lowercase();
            match std.as_str() {
                "c89" => Class::C89,
                "c99" => Class::C99,
                "c11" => Class::C11,
                _ => return Err(bad(&std)),
            }
        }
        "cxxcode" => {
            let std = kw.string("standard", "c++11")?.to_lowercase();
            match std.as_str() {
                "c++98" => Class::Cxx98,
                "c++11" => Class::Cxx11,
                "c++17" => Class::Cxx17,
                _ => return Err(bad(&std)),
            }
        }
        "fcode" => Class::Fortran,
        "rust_code" => Class::Rust,
        "jscode" => Class::Js,
        "julia_code" => Class::Julia,
        "octave_code" => Class::Octave,
        "rcode" => Class::R,
        "glsl_code" => Class::Glsl,
        "maple_code" => Class::Maple,
        "mathematica_code" => Class::Mathematica,
        "pycode" => Class::Python,
        _ => return Err(Error::Unsupported(format!("no code printer {func}"))),
    })
}

/// A `Tuple`'s items.
fn tuple_items(name: &str, v: &Expr) -> Result<Vec<Expr>> {
    match v.node() {
        Node::Compound(Compound::Tuple, a) => Ok(a.to_vec()),
        _ => Err(Error::Type(format!("{name} must be a Tuple, not {v}"))),
    }
}

/// A string given as a symbol.
fn name_of(what: &str, v: &Expr) -> Result<String> {
    match v.node() {
        Node::Symbol(_) => Ok(crate::display::to_str(v)),
        _ => Err(Error::Type(format!(
            "{what} must be a string (a symbol), not {v}"
        ))),
    }
}

/// `user_functions`: a `Tuple` of `(name, value)` pairs, each value the
/// name the function prints as. (SymPy's conditional entries, lists of
/// Python predicates, need the Python bindings.)
fn user_functions(v: &Expr) -> Result<Vec<(String, Known)>> {
    tuple_items("user_functions", v)?
        .iter()
        .map(|pair| {
            let kv = tuple_items("a user_functions entry", pair)?;
            match kv.as_slice() {
                [k, v] => Ok((
                    name_of("a user_functions key", k)?,
                    Known::Name(name_of("a user_functions value", v)?),
                )),
                _ => Err(Error::Type(format!(
                    "a user_functions entry must be a (name, value) pair, not {pair}"
                ))),
            }
        })
        .collect()
}

/// `dict.update`: replaced entries keep their place.
fn update_known(table: &mut Vec<(String, Known)>, items: Vec<(String, Known)>) {
    for (k, v) in items {
        match table.iter_mut().find(|(k2, _)| *k2 == k) {
            Some(slot) => slot.1 = v,
            None => table.push((k, v)),
        }
    }
}

/// The printer of `class` with SymPy's `__init__(settings)` applied.
fn printer(class: Class, kw: &mut Kwargs<'_>, structured: bool) -> Result<CodePrinter<'static>> {
    let known = known_settings(class);
    if let Some(k) = kw.unread().into_iter().find(|k| !known.contains(k)) {
        return Err(Error::Type(format!("Unknown setting '{k}'.")));
    }
    let mut s = defaults(class);
    if structured && let Some(order) = kw.opt_expr("order") {
        let name = name_of("order", &order)?;
        s.order =
            crate::display::settings::PrintOrder::from_name(Some(&name)).ok_or_else(|| {
                Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{name}'"
                ))
            })?;
    }
    if let Some(p) = kw.opt_expr("precision") {
        s.precision = match p.as_number() {
            Some(Number::Integer(i)) => i
                .to_i64()
                .ok_or_else(|| Error::InvalidArgument("precision is too large".into()))?,
            _ => {
                return Err(Error::Type(format!(
                    "precision must be an integer, not {p}"
                )));
            }
        };
    }
    if let Some(v) = kw.opt_expr("full_prec") {
        s.full_prec = match v.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            Node::Symbol(_) if crate::display::to_str(&v) == "auto" => None,
            _ => {
                return Err(Error::Type(format!(
                    "full_prec must be a boolean or auto, not {v}"
                )));
            }
        };
    }
    s.inline = kw.bool("inline", s.inline)?;
    s.human = kw.bool("human", true)?;
    if !s.human && !structured {
        return Err(Error::Unsupported(
            "human=False (a tuple result) in the C API".into(),
        ));
    }
    s.strict = kw.bool("strict", s.human && s.strict)?;
    s.allow_unknown_functions = kw.bool("allow_unknown_functions", s.allow_unknown_functions)?;
    s.error_on_reserved = kw.bool("error_on_reserved", s.error_on_reserved)?;
    s.reserved_word_suffix = kw.string("reserved_word_suffix", &s.reserved_word_suffix)?;
    s.contract = kw.bool("contract", s.contract)?;
    if let Some(u) = kw.opt_expr("user_functions") {
        let items = user_functions(&u)?;
        update_known(&mut s.known_functions, items);
    }
    if let Some(d) = kw.opt_expr("dereference") {
        s.dereference = tuple_items("dereference", &d)?;
    }
    match class.family() {
        Family::Fortran => {
            let std = kw.int("standard", 77)?;
            if !super::fortran::STANDARDS.contains(&std) {
                return Err(Error::InvalidArgument(format!(
                    "Unknown Fortran standard: {std}"
                )));
            }
            s.fortran_standard = std;
            s.free_form = match kw.string("source_format", "fixed")?.as_str() {
                "free" => true,
                "fixed" => false,
                f => {
                    return Err(Error::InvalidArgument(format!(
                        "Unknown source format: {f}"
                    )));
                }
            };
            s.name_mangling = kw.bool("name_mangling", s.name_mangling)?;
        }
        Family::Python => {
            if class == Class::Torch {
                s.tensor.requires_grad = kw.bool("requires_grad", false)?;
                s.tensor.dtype = kw.string("dtype", &s.tensor.dtype)?;
                if let Some(v) = kw.opt_expr("torch_version") {
                    s.tensor.version = Some(name_of("torch_version", &v)?);
                }
            } else if class == Class::Tensorflow {
                if let Some(v) = kw.opt_expr("tensorflow_version") {
                    s.tensor.version = Some(name_of("tensorflow_version", &v)?);
                }
            }
            s.fully_qualified_modules =
                kw.bool("fully_qualified_modules", s.fully_qualified_modules)?;
            if kw.string("standard", "python3")? != "python3" {
                return Err(Error::InvalidArgument("Only Python 3 is supported.".into()));
            }
        }
        _ => {}
    }
    if let Some(k) = kw.unread().first() {
        return Err(Error::Unsupported(format!("the setting {k} in the C API")));
    }
    Ok(CodePrinter::new(class, s))
}

/// The SymPy class of a printer of `class`.
fn printer_name(class: Class) -> &'static str {
    match class {
        Class::C89 => "C89CodePrinter",
        Class::C99 => "C99CodePrinter",
        Class::C11 => "C11CodePrinter",
        Class::Cxx98 => "CXX98CodePrinter",
        Class::Cxx11 => "CXX11CodePrinter",
        Class::Cxx17 => "CXX17CodePrinter",
        Class::Fortran => "FCodePrinter",
        Class::Rust => "RustCodePrinter",
        Class::Js => "JavascriptCodePrinter",
        Class::Julia => "JuliaCodePrinter",
        Class::Octave => "OctaveCodePrinter",
        Class::R => "RCodePrinter",
        Class::Glsl => "GLSLPrinter",
        Class::Maple => "MapleCodePrinter",
        Class::Mathematica => "MCodePrinter",
        Class::Lambda => "LambdaPrinter",
        Class::Torch => "TorchPrinter",
        Class::Tensorflow => "TensorflowPrinter",
        _ => "PythonCodePrinter",
    }
}

/// The marker of SymPy's `PrintMethodNotImplementedError` (a
/// `NotImplementedError`) in an [`Error::NotImplemented`] message.
pub const PRINT_METHOD_NOT_IMPLEMENTED: &str = "PrintMethodNotImplementedError: ";

/// The marker of SymPy's `AssignmentError` in an
/// [`Error::InvalidArgument`] message.
pub const ASSIGNMENT_ERROR: &str = "AssignmentError: ";

/// A printing error as the exception SymPy raises, by name.
fn print_error(class: Class, e: PrintError) -> Error {
    let printer = printer_name(class);
    match e {
        PrintError::NotSupported { expr, method } => {
            let mut msg = format!(
                "{PRINT_METHOD_NOT_IMPLEMENTED}Unsupported by {}: {}",
                bela_printing::sympy_class_repr(printer, false),
                bela_printing::sympy_type_repr(&expr)
            );
            if let Some(m) = method {
                msg.push_str(&format!("\nPrinter has no method: {m}"));
            }
            msg.push_str(
                "\nSet the printer option 'strict' to False in order to generate partially printed code.",
            );
            Error::NotImplemented(msg)
        }
        PrintError::Assignment(m) => Error::InvalidArgument(format!("{ASSIGNMENT_ERROR}{m}")),
        PrintError::UnboundLocal(m) => Error::UnboundLocal(m),
        PrintError::Key(k) => Error::Key(k),
        PrintError::KeyObject(e) => Error::KeyExpr(e),
        PrintError::NoMethod(m) => {
            Error::Attribute(format!("'{printer}' object has no attribute '_print_{m}'"))
        }
        PrintError::Value(m) => Error::InvalidArgument(m),
        PrintError::Type(m) => Error::Type(m),
        PrintError::NotImplemented(m) => Error::NotImplemented(m),
        PrintError::DerivativeArgs => Error::InvalidArgument(format!(
            "{printer}._print_Derivative(...) only supports functions with symbols as arguments."
        )),
        PrintError::Recursion => Error::Recursion(bela_core::recursion::RECURSION_MSG.into()),
        PrintError::Index(m) => Error::Index(m),
        PrintError::Hook => Error::Unsupported("printing that needs Python".into()),
        PrintError::Other(e) => e,
    }
}

/// SymPy's `func(e, assign_to, **settings)` for a code-printing function
/// of [`NAMES`] (`mathematica_code` and `pycode` take no `assign_to`).
pub fn code(
    func: &str,
    e: &Expr,
    assign_to: Option<&Expr>,
    settings: &[(&str, Expr)],
) -> Result<String> {
    let mut kw = Kwargs::new(func, settings);
    if let Some(r) = super::text::print(func, e, assign_to, &mut kw) {
        let s = r?;
        kw.finish()?;
        return Ok(s);
    }
    let lhs = assign_to.map(|a| Item::Expr(a.clone()));
    code_with(func, &Item::Expr(e.clone()), lhs.as_ref(), kw)
}

/// `func(item, assign_to, **settings)` for a code printer: [`code`] of a
/// printed object that may hold Python containers (`ccode([x, y])`), as
/// `CodePrinter.doprint`'s `_convert_python_lists` and `sympify` leave it.
pub fn code_item(
    func: &str,
    item: &Item,
    assign_to: Option<&Item>,
    settings: &[(&str, Expr)],
) -> Result<String> {
    code_with(func, item, assign_to, Kwargs::new(func, settings))
}

fn code_with(
    func: &str,
    item: &Item,
    assign_to: Option<&Item>,
    mut kw: Kwargs<'_>,
) -> Result<String> {
    let class = class_of(func, &mut kw)?;
    if assign_to.is_some() && matches!(class, Class::Mathematica | Class::Python) {
        return Err(Error::Type(format!(
            "{func}() got an unexpected keyword argument 'assign_to'"
        )));
    }
    class_with(class, item, assign_to, kw)
}

/// Print an object with an explicit engine printer class, without by-name dispatch.
/// Settings use the same representation and validation as [`code_item`].
pub fn class_item(
    class: Class,
    item: &Item,
    assign_to: Option<&Item>,
    settings: &[(&str, Expr)],
) -> Result<String> {
    class_with(
        class,
        item,
        assign_to,
        Kwargs::new(printer_name(class), settings),
    )
}

/// A value-returning printer entrypoint, including the three-part
/// `human=False` result. The flag distinguishes it from ordinary text.
/// Unlike string-only entrypoints it does not discard recorded symbols.
pub fn class_item_output(
    class: Class,
    item: &Item,
    assign_to: Option<&Item>,
    settings: &[(&str, Expr)],
) -> Result<(String, super::State, bool)> {
    let mut kw = Kwargs::new(printer_name(class), settings);
    let mut p = printer(class, &mut kw, true)?;
    if p.settings().human {
        let code = p
            .doprint(item, assign_to)
            .map_err(|e| print_error(class, e))?;
        return Ok((code, p.state, true));
    }
    let body = p
        .print_body(item, assign_to)
        .map_err(|e| print_error(class, e))?;
    let code = p.format_lines(&body).map_err(|e| print_error(class, e))?;
    Ok((code, p.state, false))
}

/// Printer._print for repr-derived classes, without CodePrinter's formatting
/// and assignment protocol (which those classes do not implement).
pub fn class_raw_item_with_state(
    class: Class,
    item: &Item,
    settings: &[(&str, Expr)],
) -> Result<(String, super::State)> {
    let mut p = printer(class, &mut Kwargs::new(printer_name(class), settings), true)?;
    let text = p
        .print_root(item, 0, false, &super::Root::default())
        .map_err(|e| print_error(class, e))?;
    Ok((text, p.state))
}

/// Print with the same settings validation as [`class_item`], retaining the
/// printer's recorded imports, headers and other metadata for source renderers.
pub fn class_item_with_state(
    class: Class,
    item: &Item,
    assign_to: Option<&Item>,
    settings: &[(&str, Expr)],
) -> Result<(String, super::State)> {
    class_with_state(
        class,
        item,
        assign_to,
        Kwargs::new(printer_name(class), settings),
    )
}

/// Apply validated settings and the class's native printing mathematics.
fn class_with(
    class: Class,
    item: &Item,
    assign_to: Option<&Item>,
    kw: Kwargs<'_>,
) -> Result<String> {
    class_with_state(class, item, assign_to, kw).map(|(code, _)| code)
}

fn class_with_state(
    class: Class,
    item: &Item,
    assign_to: Option<&Item>,
    mut kw: Kwargs<'_>,
) -> Result<(String, super::State)> {
    let mut p = printer(class, &mut kw, false)?;
    let item = match item {
        Item::Expr(e) if class == Class::Rust => {
            Item::Expr(super::rust::prepare::prepare(&p, e).map_err(|err| print_error(class, err))?)
        }
        other => other.clone(),
    };
    let code = p
        .doprint(&item, assign_to)
        .map_err(|err| print_error(class, err))?;
    Ok((code, p.state))
}
