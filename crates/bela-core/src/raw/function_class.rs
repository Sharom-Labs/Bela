//! A function class (`f = Function('f')`, `cos`) kept as it is among the
//! arguments of a `Tuple` or a `Subs` (SymPy's non-strict `sympify` leaves
//! a class unchanged: `Subs(Derivative(f(f(x)), x), f, cos)`). Each class
//! is an atom of a placeholder class of its own; the bindings hand it out
//! as the Python class.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::function::FunctionHead;
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use crate::{Context, Expr, Func, Node};

/// The function a class makes: a built-in one or a `Function` head.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FunctionRef {
    Builtin(Func),
    Head(FunctionHead),
}

impl FunctionRef {
    /// The class name.
    pub fn name(&self) -> &str {
        match self {
            FunctionRef::Builtin(f) => f.name(),
            FunctionRef::Head(h) => h.name(),
        }
    }

    /// Whether the class takes `n` arguments (`n in cls.nargs`).
    pub fn accepts(&self, n: usize) -> bool {
        match self {
            FunctionRef::Builtin(f) => f.nargs().is_none_or(|v| v.contains(&n)),
            FunctionRef::Head(h) => h.nargs().is_none_or(|v| v.contains(&n)),
        }
    }

    /// `cls(*args)`.
    pub fn apply(&self, ctx: &Context, args: &[Expr]) -> crate::Result<Expr> {
        match self {
            FunctionRef::Builtin(f) => ctx.func(*f, args),
            FunctionRef::Head(h) => ctx.apply(h, args),
        }
    }

    /// Whether `e` is an application of this class (`e.func == cls`).
    pub fn applied_in(&self, e: &Expr) -> bool {
        match (self, e.node()) {
            (FunctionRef::Builtin(f), Node::Func(g, _)) => f == g,
            (FunctionRef::Head(h), Node::Apply(g, _)) => h == g,
            _ => false,
        }
    }
}

struct Holder(FunctionRef);

impl OpaqueDef for Holder {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn str(&self, _e: &Expr) -> Option<String> {
        Some(self.0.name().to_string())
    }

    /// `ReprPrinter._print_FunctionClass`: `Function('f')` for an
    /// undefined function, else the name.
    fn repr(&self, _e: &Expr) -> Option<String> {
        Some(match &self.0 {
            FunctionRef::Head(h) if h.is_undefined() => format!(
                "Function({})",
                crate::display::strings::py_str_repr(h.name())
            ),
            f => f.name().to_string(),
        })
    }

    /// A class has no free symbols (`Derivative._eval_subs` reads a
    /// class's as the empty set).
    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        Some(vec![])
    }
}

fn class(f: &FunctionRef) -> OpaqueClass {
    static CLASSES: OnceLock<Mutex<HashMap<FunctionRef, OpaqueClass>>> = OnceLock::new();
    let mut classes = CLASSES.get_or_init(Default::default).lock().unwrap();
    classes
        .entry(f.clone())
        .or_insert_with(|| {
            OpaqueClass::new(
                ClassSpec {
                    name: f.name().into(),
                    // `default_sort_key` of a class: `(0, 0, type name)`.
                    class_key: (0, 0),
                    kind: OpaqueKind::Atom,
                    precedence: None,
                    given: vec![],
                    fact_hooks: 0,
                    hooks: hooks::STR | hooks::REPR | hooks::FREE_SYMBOLS,
                },
                Box::new(Holder(f.clone())),
            )
            .expect("no assumptions")
        })
        .clone()
}

/// The function class `f`, as an argument.
pub fn function_class(ctx: &Context, f: &FunctionRef) -> Expr {
    ctx.opaque(&class(f), &[]).expect("no arguments")
}

/// The function class of a [`function_class`] node.
pub fn as_function_class(e: &Expr) -> Option<&FunctionRef> {
    match e.node() {
        Node::Opaque(c, _) => c.def().as_any().downcast_ref::<Holder>().map(|h| &h.0),
        _ => None,
    }
}
