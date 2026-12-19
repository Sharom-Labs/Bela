//! PR4: source planning over generic live runtime protocols. Actual imports,
//! Python compilation/execution and function identity stay with the adapter.
mod docstring;
mod lambdastr;
mod namespace;
mod printer;
mod protocol;
mod source;
use crate::op::{Lit, opt, pos};
use crate::{Op, Ty, Value};

pub static SOURCE: Op = Op::function(
    "printing_pr4.source",
    "sympy_bela._runtime.printing_pr4_source",
    &[
        pos("funcname", Ty::Any),
        pos("args", Ty::Any),
        pos("expr", Ty::Any),
        pos("printer", Ty::Any),
        opt("dummify", Ty::Any, Lit::Bool(false)),
        opt("cses", Ty::Any, Lit::None),
        opt("bindings", Ty::Any, Lit::None),
    ],
    Ty::Str,
    source::source,
)
.borrow_objects();
pub static IMP_NAMESPACE: Op = Op::function(
    "printing_pr4.imp_namespace",
    "sympy_bela._runtime.printing_pr4_imp_namespace",
    &[
        pos("expr", Ty::Any),
        opt("namespace", Ty::Any, Lit::None),
        opt("bindings", Ty::Any, Lit::None),
    ],
    Ty::Any,
    namespace::namespace,
)
.borrow_objects();
pub static NAMES: Op = Op::function(
    "printing_pr4.names",
    "sympy_bela._runtime.printing_pr4_names",
    &[pos("kind", Ty::Str)],
    Ty::Any,
    |c, a| {
        let names = match c.string(&a.value(0), "kind")?.as_str() {
            "str" => bela_printing::names::STR,
            "repr" => bela_printing::names::REPR,
            _ => {
                return Err(bela_core::Error::InvalidArgument(
                    "unknown printer method inventory".into(),
                )
                .into());
            }
        };
        Ok(Value::Tuple(
            names.iter().map(|name| Value::str(name)).collect(),
        ))
    },
);
pub static PRINTER_SELECT: Op = Op::function(
    "printing_pr4.printer_select",
    "sympy_bela._runtime.printing_pr4_printer_select",
    &[pos("namespaces", Ty::Any)],
    Ty::Any,
    printer::select,
)
.borrow_objects();
pub static PRINTER_SETTINGS: Op = Op::function(
    "printing_pr4.printer_settings",
    "sympy_bela._runtime.printing_pr4_printer_settings",
    &[pos("namespaces", Ty::Any)],
    Ty::Any,
    printer::settings,
)
.borrow_objects();
pub static LEGACY_LAMBDASTR: Op = Op::function(
    "printing_pr4.legacy_lambdastr",
    "sympy_bela._runtime.printing_pr4_legacy_lambdastr",
    &[
        pos("args", Ty::Any),
        pos("expr", Ty::Any),
        opt("printer", Ty::Any, Lit::None),
        opt("dummify", Ty::Any, Lit::None),
        opt("environment", Ty::Any, Lit::None),
    ],
    Ty::Str,
    lambdastr::run,
)
.borrow_objects();
pub static TOO_LARGE: Op = Op::function(
    "printing_pr4.too_large",
    "sympy_bela._runtime.printing_pr4_too_large",
    &[
        pos("expr", Ty::Any),
        pos("limit", Ty::Any),
        pos("count", Ty::Any),
        opt("environment", Ty::Any, Lit::None),
    ],
    Ty::Any,
    docstring::run,
)
.borrow_objects();
crate::register_ops! { SOURCE, IMP_NAMESPACE, NAMES, PRINTER_SELECT, PRINTER_SETTINGS, LEGACY_LAMBDASTR, TOO_LARGE, }
