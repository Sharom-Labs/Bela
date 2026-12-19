//! SymPy's `PrettyPrinter`: `pretty(e, **settings)`, 2D pictures of
//! expressions in Unicode or ASCII.
//!
//! The printer walks the tree as SymPy's `_print` does, offering each node
//! to the [`PrettyHook`] first, through which the bindings call a Python
//! subclass's `_print_<Class>` method or a class's `_pretty`; a node not
//! hooked is drawn here by its class.
//!
//! - [`symbology`]: the symbols (Greek letters, brackets, operators,
//!   ...), in Unicode or ASCII.
//! - [`stringpict`]: the pictures and their layout.
//! - [`settings`]: the printer's settings.
//! - [`arith`]: numbers, symbols, sums, products, powers and roots.
//! - [`functions`]: functions, with their per-function forms.
//! - [`logic`]: relationals, logic, `Piecewise`.
//! - [`sets`]: the number sets, intervals, ranges and set operations.
//! - [`calculus`]: derivatives, integrals, sums and products, limits,
//!   `Order`, `Subs`.
//! - [`containers`]: tuples, dicts, matrices and other grids.
//! - [`classes`]: the classes bela implements as user classes
//!   (`Lambda`, categories, differential geometry, ...).
//! - [`vector`]: the classes of `sympy.vector`.
//!
//! The output follows SymPy 1.14's `sympy/printing/pretty` character for
//! character. Copyright (c) SymPy Development Team, BSD-3-Clause (the
//! printing rules).

mod arith;
mod arrays;
mod calculus;
pub mod classes;
mod compound;
pub mod containers;
pub mod dyadic;
mod functions;
mod hyper;
mod logic;
mod matrices;
mod sets;
pub mod settings;
pub mod stringpict;
pub mod symbology;
mod vector;

#[cfg(test)]
mod tests;

use crate::expr::{Expr, Node};

use super::settings::TermsHook;
use super::terms_in_order;

pub use settings::PrettySettings;
pub use stringpict::render::Render;
pub use stringpict::{Laid, Part, Pict, binding};

/// What a [`PrettyHook`] did with a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hooked {
    /// It drew the node.
    Form(Pict),
    /// The node is drawn by the printer's own method for the class named
    /// (a subclass of a class SymPy draws, without a method of its own).
    As(String),
}

/// Draws a node first: a printer subclass's own `_print_<Class>` method
/// or the expression's `_pretty`. Called with the node and the printer's
/// level while drawing it; None leaves the node to the Rust printer.
pub type PrettyHook<'a> = Box<dyn FnMut(&Expr, u32) -> Option<Hooked> + 'a>;

/// An error SymPy's printer raises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrettyError {
    NotImplemented(String),
    Value(String),
    Evaluation(crate::error::Error),
}

/// An object a printer method draws: an expression, a picture already
/// drawn, or a string (drawn as itself).
#[derive(Clone, Debug)]
pub enum Obj {
    Expr(Expr),
    Pict(Pict),
    Str(String),
}

impl From<&Expr> for Obj {
    fn from(e: &Expr) -> Obj {
        Obj::Expr(e.clone())
    }
}

impl From<Pict> for Obj {
    fn from(p: Pict) -> Obj {
        Obj::Pict(p)
    }
}

impl From<&str> for Obj {
    fn from(s: &str) -> Obj {
        Obj::Str(s.to_string())
    }
}

/// How the root node is drawn when a `_print_<method>` of the printer is
/// called directly, with its keyword arguments.
#[derive(Clone, Debug, Default)]
pub struct Root {
    /// The method, when it may differ from the node's own.
    pub method: Option<String>,
    /// `_print_Add(expr, order=...)`.
    pub order: Option<super::PrintOrder>,
    /// `_print_Symbol(e, bold_name=...)`.
    pub bold: bool,
    /// `_print_Function(e, sort=...)`.
    pub sort: bool,
    /// `_print_Function(e, func_name=...)`.
    pub func_name: Option<String>,
    /// `_print_Function(e, left=..., right=...)`.
    pub left: Option<String>,
    pub right: Option<String>,
    /// `_print_Implies(e, altchar=...)`, `_print_Equivalent(e, altchar=...)`.
    pub altchar: Option<String>,
}

/// SymPy's `PrettyPrinter`, with its settings and hooks.
pub struct PrettyPrinter<'a> {
    /// SymPy's `_print_level`.
    level: i64,
    s: PrettySettings,
    /// `_use_unicode`: the `use_unicode` setting, else the global flag.
    unicode: bool,
    native: bool,
    hook: Option<PrettyHook<'a>>,
    /// Don't call the hook for the next node.
    skip_hook: bool,
    terms_hook: Option<TermsHook<'a>>,
    /// An error raised while drawing.
    error: Option<PrettyError>,
}

impl<'a> PrettyPrinter<'a> {
    pub fn new(s: PrettySettings) -> PrettyPrinter<'a> {
        let unicode = s.use_unicode == Some(true) || symbology::use_unicode();
        PrettyPrinter {
            level: 0,
            s,
            unicode,
            native: false,
            hook: None,
            skip_hook: false,
            terms_hook: None,
            error: None,
        }
    }

    /// The printer's settings.
    pub fn settings(&self) -> &PrettySettings {
        &self.s
    }

    /// Whether the printer draws in Unicode (`_use_unicode`).
    pub fn unicode(&self) -> bool {
        self.unicode
    }

    /// Draw through `hook` first (see [`PrettyHook`]).
    pub fn set_hook(&mut self, hook: PrettyHook<'a>) {
        self.hook = Some(hook);
    }

    /// Order the terms of sums with `hook` instead of by the `order`
    /// setting.
    pub fn set_terms_hook(&mut self, hook: TermsHook<'a>) {
        self.terms_hook = Some(hook);
    }

    /// The error drawing raised, if any.
    pub fn take_error(&mut self) -> Option<PrettyError> {
        self.error.take()
    }

    /// `_print(e)` from a method running at `level`; with `skip_root`, the
    /// hook isn't consulted for `e` itself.
    pub fn print_at(&mut self, e: &Expr, level: i64, skip_root: bool) -> Pict {
        self.print_root(e, level, skip_root, &Root::default())
    }

    /// `_print_<method>(e, **kwargs)` called directly from a method running
    /// at `level`.
    pub fn print_root(&mut self, e: &Expr, level: i64, skip_root: bool, root: &Root) -> Pict {
        self.level = level + 1;
        self.skip_hook = skip_root;
        let p = match self.call_hook(e) {
            Some(Hooked::Form(p)) => p,
            Some(Hooked::As(name)) => self.print_as(e, &name),
            None => match &root.method {
                Some(m) => self.print_method(e, m, root),
                None => self.print_node(e),
            },
        };
        self.level -= 1;
        self.skip_hook = false;
        p
    }

    /// `doprint(e)` before rendering: the picture of `e`.
    pub fn doprint(&mut self, e: &Expr) -> Pict {
        self.print_at(e, 0, false)
    }

    /// How the settings render a picture, with `columns` for the terminal
    /// width when `num_columns` isn't set.
    pub fn render_settings(&self, terminal: impl FnOnce() -> i64) -> Render {
        Render {
            wrap: self.s.wrap_line,
            columns: self.s.num_columns.unwrap_or_else(terminal),
            unicode: self.s.use_unicode == Some(true) || symbology::use_unicode(),
        }
    }

    fn call_hook(&mut self, e: &Expr) -> Option<Hooked> {
        if std::mem::take(&mut self.skip_hook) {
            return None;
        }
        let level = self.level.max(0) as u32;
        self.hook.as_mut().and_then(|h| h(e, level))
    }

    /// `_print(e)`.
    pub fn print(&mut self, e: &Expr) -> Pict {
        crate::recursion::nested_n_or(
            crate::recursion::PRINT_WEIGHT,
            || Pict::atom(""),
            || self.print_guarded(e),
        )
    }

    fn print_guarded(&mut self, e: &Expr) -> Pict {
        self.level += 1;
        let p = match self.call_hook(e) {
            Some(Hooked::Form(p)) => p,
            Some(Hooked::As(name)) => self.print_as(e, &name),
            None => self.print_node(e),
        };
        self.level -= 1;
        p
    }

    /// `_print(obj)`: an expression drawn, a picture as it is
    /// (`_print_stringPict`), a string as itself.
    pub(crate) fn print_obj(&mut self, o: &Obj) -> Pict {
        match o {
            Obj::Expr(e) => self.print(e),
            Obj::Pict(p) => p.clone(),
            Obj::Str(s) => Pict::atom(s),
        }
    }

    /// `_print(Symbol(name))`.
    pub(crate) fn print_symbol_named(&mut self, name: &str) -> Pict {
        let s = crate::expr::Context::global().symbol(name);
        self.print(&s)
    }

    /// Records an error.
    pub fn fail(&mut self, e: PrettyError) {
        if self.error.is_none() {
            self.error = Some(e);
        }
    }

    /// The terms of a sum in the printer's order (`_as_ordered_terms`).
    pub(crate) fn terms(&mut self, e: &Expr, order: Option<super::PrintOrder>) -> Vec<Expr> {
        if order.is_none()
            && let Some(h) = self.terms_hook.as_mut()
        {
            return h(e);
        }
        terms_in_order(e, order.unwrap_or(self.s.order))
    }

    /// `_print_seq(seq, left, right, delimiter, parenthesize,
    /// ifascii_nougly)`: the items joined by `delimiter`, between brackets
    /// (one line high in ASCII with `ifascii_nougly`).
    pub(crate) fn seq_with(
        &mut self,
        items: &[Obj],
        left: Option<&str>,
        right: Option<&str>,
        delimiter: &str,
        parenthesize: &dyn Fn(&Obj) -> bool,
        ifascii_nougly: bool,
    ) -> Pict {
        let mut forms: Vec<Pict> = Vec::with_capacity(items.len());
        for item in items {
            let mut p = self.print_obj(item);
            if parenthesize(item) {
                p = Pict::laid_atom(p.parens());
            }
            forms.push(p);
        }
        seq_layout(&forms, left, right, delimiter, ifascii_nougly)
    }

    /// `_print_seq(seq, left, right)` with `, ` between the items.
    pub fn seq(&mut self, items: &[Obj], left: Option<&str>, right: Option<&str>) -> Pict {
        self.seq_with(items, left, right, ", ", &|_| false, true)
    }

    /// `_print_seq` of expressions.
    pub(crate) fn seq_exprs(
        &mut self,
        items: &[Expr],
        left: Option<&str>,
        right: Option<&str>,
    ) -> Pict {
        let objs: Vec<Obj> = items.iter().map(Obj::from).collect();
        self.seq(&objs, left, right)
    }

    /// `_print_seq(items, None, None, delimiter, parenthesize)` of
    /// expressions.
    pub(crate) fn seq_joined(
        &mut self,
        items: &[Expr],
        delimiter: &str,
        parenthesize: &dyn Fn(&Expr) -> bool,
    ) -> Pict {
        let objs: Vec<Obj> = items.iter().map(Obj::from).collect();
        let paren = |o: &Obj| matches!(o, Obj::Expr(e) if parenthesize(e));
        self.seq_with(&objs, None, None, delimiter, &paren, true)
    }

    /// Draws a node by its class.
    fn print_node(&mut self, e: &Expr) -> Pict {
        match e.node() {
            Node::Number(n) => self.print_number(e, n),
            Node::Special(s) => self.print_special(*s),
            Node::Symbol(_) => self.print_symbol(e, false),
            Node::Str(s) => Pict::atom(s),
            Node::Add(_) => self.print_add(e, None),
            Node::Mul(_) => self.print_mul(e),
            Node::Pow(_) => self.print_pow(e),
            Node::Func(..) | Node::Apply(..) => self.print_function(e),
            // An extension class: its printer rules, else the generic form.
            Node::Compound(k @ crate::Compound::Ext(h), a) => {
                match crate::ext::family(h.family).and_then(|r| r.pretty(self, e)) {
                    Some(p) => p,
                    None => self.print_compound(e, *k, a),
                }
            }
            Node::Compound(k, a) => self.print_compound(e, *k, a),
            // A subsystem's class that is a `Function` (`Wavefunction`).
            Node::Opaque(c, _) if c.ext_flags() & bela_core::ext::opaque_flags::FUNCTION != 0 => {
                self.function_form(e, &functions::FnOpts::default())
            }
            Node::Opaque(..)
                if let Some(p) = crate::ext::opaque().find_map(|r| r.pretty(self, e)) =>
            {
                p
            }
            Node::Opaque(c, a) if c.name() == "ArrayDerivative" => {
                // The public array shell inherits Derivative's renderer.
                self.print_derivative(a)
            }
            Node::Opaque(c, _) => {
                if let Some(native) = crate::opaque::native_assoc(e) {
                    return if crate::opaque::assoc_is_mul(e) == Some(true) {
                        self.print_mul(&native)
                    } else {
                        self.print_add(&native, None)
                    };
                }
                if let Some(matrix) = bela_matrices::expressions::class(e) {
                    return self.print_matrix(e, matrix, e.args());
                }
                if let Some(r) = crate::indexed::pretty(e, |a| self.print(a)) {
                    return r;
                }
                let name = c.name().to_string();
                self.print_class(e, &name)
            }
            // `Node` is `#[non_exhaustive]` outside the kernel; every
            // variant is matched above.
            _ => unreachable!("unmatched Node variant"),
        }
    }

    /// Draws a node with the printer's method for the class `name`.
    fn print_as(&mut self, e: &Expr, name: &str) -> Pict {
        match (name, e.node()) {
            (_, Node::Opaque(class, _))
                if (name == class.name() || name == "Add" || name == "Mul")
                    && let Some(native) = crate::opaque::native_assoc(e) =>
            {
                self.print_node(&native)
            }
            ("Derivative", Node::Opaque(_, a)) => self.print_derivative(a),
            (_, Node::Opaque(..)) => self.print_class(e, name),
            ("Symbol" | "Dummy" | "Wild", _) => self.print_symbol(e, false),
            ("Atom", _) => self.print_atom(e),
            _ => self.print_node(e),
        }
    }

    /// `_print_<method>(e, **kwargs)` called directly.
    fn print_method(&mut self, e: &Expr, method: &str, root: &Root) -> Pict {
        if matches!(method, "Add" | "Mul")
            && let Some(native) = crate::opaque::native_assoc(e)
        {
            return self.print_method(&native, method, root);
        }
        match (method, e.node()) {
            ("Add", _) => self.print_add(e, root.order),
            ("Mul", Node::Mul(_)) => self.print_mul(e),
            ("Symbol" | "RandomSymbol", _) => self.print_symbol(e, root.bold),
            ("Function", Node::Func(..) | Node::Apply(..)) => {
                let o = functions::FnOpts {
                    sort: root.sort,
                    func_name: root.func_name.clone(),
                    left: root.left.clone().unwrap_or_else(|| "(".into()),
                    right: root.right.clone().unwrap_or_else(|| ")".into()),
                };
                self.function_form(e, &o)
            }
            ("Implies" | "Equivalent", Node::Compound(k, a)) => {
                self.print_logic(*k, a, root.altchar.as_deref())
            }
            ("Atom", _) => self.print_atom(e),
            _ => self.print_node(e),
        }
    }

    /// `emptyPrinter(e)`: `str(e)` as an atom.
    pub(crate) fn empty(&self, e: &Expr) -> Pict {
        Pict::atom(&super::to_str(e))
    }
}

/// The layout of `_print_seq`: the pictures joined by `delimiter`,
/// between brackets (one line high in ASCII with `ifascii_nougly`).
pub fn seq_layout(
    forms: &[Pict],
    left: Option<&str>,
    right: Option<&str>,
    delimiter: &str,
    ifascii_nougly: bool,
) -> Pict {
    let s = if forms.is_empty() {
        Pict::new("", 0)
    } else {
        let mut parts: Vec<Part<'_>> = Vec::with_capacity(2 * forms.len());
        for (i, p) in forms.iter().enumerate() {
            if i > 0 {
                parts.push(Part::Str(delimiter));
            }
            parts.push(Part::Pict(p));
        }
        Pict::laid_atom(stringpict::next(&parts))
    };
    let laid = s
        .parens_with(left, right, ifascii_nougly)
        .unwrap_or_else(|| (s.joined(), s.baseline));
    Pict::laid_atom(laid)
}

/// `pretty(e)` with the default settings (and the current global Unicode
/// flag), not wrapped.
pub fn to_pretty(e: &Expr) -> String {
    let mut p = PrettyPrinter::new(PrettySettings::default());
    p.doprint(e).joined()
}

/// Mathematical native display of a one-branch Piecewise as a restriction.
pub fn to_native_pretty(e: &Expr) -> Result<String, PrettyError> {
    let mut printer = PrettyPrinter::new(PrettySettings {
        use_unicode: Some(true),
        ..Default::default()
    });
    printer.native = true;
    let text = printer.doprint(e).joined();
    printer.take_error().map_or(Ok(text), Err)
}

pub mod slim_pr2;

pub mod slim_pr2_names;
