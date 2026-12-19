//! A Python string kept as it is among the arguments of a `Tuple` built
//! with `sympify=False` (SymPy stores the `str` itself). The node is an
//! internal placeholder: the bindings hand it out as the Python `str`.

use std::sync::OnceLock;

use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use crate::{Context, Error, Expr, Node};

struct RawStr;

impl OpaqueDef for RawStr {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn str(&self, e: &Expr) -> Option<String> {
        as_raw_str(e).map(str::to_string)
    }

    fn repr(&self, e: &Expr) -> Option<String> {
        as_raw_str(e).map(crate::display::strings::py_str_repr)
    }

    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        crate::build::defer_error(Error::Attribute(
            "'str' object has no attribute 'free_symbols'".into(),
        ));
        Some(vec![])
    }
}

fn class() -> &'static OpaqueClass {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "str".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Basic,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::STR | hooks::REPR | hooks::FREE_SYMBOLS,
            },
            Box::new(RawStr),
        )
        .expect("no assumptions")
    })
}

/// The Python string `s`, unsympified.
pub fn raw_str(ctx: &Context, s: &str) -> Expr {
    ctx.opaque(class(), &[ctx.str_atom(s)])
        .expect("a string argument")
}

/// The string of a [`raw_str`] node.
pub fn as_raw_str(e: &Expr) -> Option<&str> {
    match e.node() {
        Node::Opaque(c, a) if c.def().as_any().is::<RawStr>() => match a.first()?.node() {
            Node::Str(s) => Some(s),
            _ => None,
        },
        _ => None,
    }
}

mod function_class;

pub use function_class::{FunctionRef, as_function_class, function_class};
