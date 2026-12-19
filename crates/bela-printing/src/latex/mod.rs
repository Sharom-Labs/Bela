//! SymPy's `LatexPrinter`: `latex(e, **settings)`.
//!
//! The printer walks the tree as SymPy's `_print` does, offering each node
//! to the [`LatexHook`] first, through which the bindings call a Python
//! subclass's `_print_<Class>` method or a class's `_latex`. A node
//! raised to a power may be printed with the exponent folded in (SymPy's
//! `exp=` keyword of the function printers), so the hook gets it too.
//!
//! - [`settings`]: the settings and the values derived from them.
//! - [`symbols`]: Greek letters, name modifiers, super- and subscripts.
//! - [`kinds`]: SymPy's class tests (`is_Function`, `is_Atom`, ...) on
//!   native nodes, and the bracket rules built on them.
//! - [`arith`]: numbers, sums, products and powers.
//! - [`functions`]: functions, with their per-function forms.
//! - [`logic`]: relationals, logic and `Piecewise`.
//! - [`sets`]: the number sets, intervals, ranges and set operations.
//! - [`calculus`]: derivatives, `Subs`, limits, sums and products, `Order`
//!   and accumulation bounds.
//! - [`classes`]: the classes bela implements as user classes
//!   (quaternions, `Lambda`, categories, differential geometry, ...).
//! - [`vector`]: the classes of `sympy.vector`.
//!
//! The output follows SymPy 1.14's `sympy/printing/latex.py` character for
//! character. Copyright (c) SymPy Development Team, BSD-3-Clause (the
//! printing rules).

mod arith;
pub mod arrays;
mod calculus;
pub mod classes;
mod functions;
pub mod kinds;
mod logic;
mod matrices;
pub mod multiline;
mod polys;
mod sets;
pub mod settings;
mod stats;
pub mod symbols;
mod vector;

#[cfg(test)]
mod tests;

use crate::expr::{Expr, Node, Special};
use crate::number::Number;

use super::precedence::precedence_traditional;
use super::settings::TermsHook;
use super::terms_in_order;

pub use settings::{DecimalSeparator, InvTrig, LatexSettings, Mode};
pub use symbols::{latex_escape, translate};

/// What a [`LatexHook`] did with a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hooked {
    /// It printed the node.
    Text(String),
    /// The node is printed by the printer's own method for the class
    /// named (a subclass of a class SymPy prints, without a method of its
    /// own).
    As(String),
    /// The node is printed by `_print_Basic`, as an instance of the class
    /// named (its Python class's `__name__`).
    Basic(String),
}

/// Prints a node first: a printer subclass's own `_print_<Class>` method
/// or the expression's `_latex`. Called with the node, the printer's level
/// and the exponent the node is raised to, if it prints with one; None
/// leaves the node to the Rust printer.
pub type LatexHook<'a> = Box<dyn FnMut(&Expr, u32, Option<&str>) -> Option<Hooked> + 'a>;

/// SymPy's `LatexPrinter`, with its settings and hooks.
pub struct LatexPrinter<'a> {
    /// SymPy's `_print_level`.
    level: i64,
    native: bool,
    s: std::borrow::Cow<'a, LatexSettings>,
    hook: Option<LatexHook<'a>>,
    /// Don't call the hook for the next node (the method that called back
    /// is printing it).
    skip_hook: bool,
    terms_hook: Option<TermsHook<'a>>,
    /// A `ValueError` raised while printing.
    error: Option<String>,
}

impl<'a> LatexPrinter<'a> {
    pub fn new(s: LatexSettings) -> LatexPrinter<'a> {
        Self::from_settings(std::borrow::Cow::Owned(s))
    }

    /// Use native mathematical names where they differ from the dialect.
    pub fn new_native(s: LatexSettings) -> LatexPrinter<'a> {
        let mut printer = Self::new(s);
        printer.native = true;
        printer
    }

    /// Reuse an immutable configuration without cloning all of its strings
    /// and symbol-name entries for every short printing operation.
    pub fn with_settings(s: &'a LatexSettings) -> LatexPrinter<'a> {
        Self::from_settings(std::borrow::Cow::Borrowed(s))
    }

    fn from_settings(s: std::borrow::Cow<'a, LatexSettings>) -> LatexPrinter<'a> {
        LatexPrinter {
            level: 0,
            native: false,
            s,
            hook: None,
            skip_hook: false,
            terms_hook: None,
            error: None,
        }
    }

    /// The printer's settings.
    pub fn settings(&self) -> &LatexSettings {
        &self.s
    }

    /// Print through `hook` first (see [`LatexHook`]).
    pub fn set_hook(&mut self, hook: LatexHook<'a>) {
        self.hook = Some(hook);
    }

    /// Order the terms of sums with `hook` (a printer subclass's own
    /// `_as_ordered_terms`), instead of by the `order` setting.
    pub fn set_terms_hook(&mut self, hook: TermsHook<'a>) {
        self.terms_hook = Some(hook);
    }

    /// The `ValueError` message printing raised, if any.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    /// `_print(e)` from a method running at `level`; with `skip_root`, the
    /// hook isn't consulted for `e` itself.
    pub fn print_at(&mut self, e: &Expr, level: i64, skip_root: bool) -> String {
        self.print_root(e, level, skip_root, &Root::default())
    }

    /// `_print_<method>(e, **kwargs)` called directly from a method running
    /// at `level`.
    pub fn print_root(&mut self, e: &Expr, level: i64, skip_root: bool, root: &Root) -> String {
        self.level = level;
        self.skip_hook = skip_root;
        self.level += 1;
        let hooked = self.call_hook(e, root.exp.as_deref());
        let s = match hooked {
            Some(Hooked::Text(s)) => s,
            Some(Hooked::As(name)) => self.print_as(e, &name, root.exp.as_deref()),
            Some(Hooked::Basic(name)) => self.print_basic_named(e, &name),
            None => match &root.method {
                Some(m) => self.print_method(e, m, root),
                None => self.print_node(e, root.exp.as_deref()),
            },
        };
        self.level -= 1;
        self.skip_hook = false;
        s
    }

    /// `doprint(e)`: the whole output, delimited as the `mode` setting
    /// says.
    pub fn doprint(&mut self, e: &Expr) -> String {
        let tex = self.print_at(e, 0, false);
        wrap_mode(&self.s, &tex)
    }

    fn call_hook(&mut self, e: &Expr, exp: Option<&str>) -> Option<Hooked> {
        if std::mem::take(&mut self.skip_hook) {
            return None;
        }
        let level = self.level.max(0) as u32;
        self.hook.as_mut().and_then(|h| h(e, level, exp))
    }

    /// `_print(e)`.
    pub fn print(&mut self, e: &Expr) -> String {
        self.print_exp(e, None)
    }

    /// `_print(e, exp=exp)`: `e` raised to the (printed) power `exp`, for
    /// the nodes that fold the exponent in.
    pub(crate) fn print_exp(&mut self, e: &Expr, exp: Option<&str>) -> String {
        crate::recursion::nested_n_or(crate::recursion::PRINT_WEIGHT, String::new, || {
            self.print_exp_guarded(e, exp)
        })
    }

    fn print_exp_guarded(&mut self, e: &Expr, exp: Option<&str>) -> String {
        self.level += 1;
        let s = match self.call_hook(e, exp) {
            Some(Hooked::Text(s)) => s,
            Some(Hooked::As(name)) => self.print_as(e, &name, exp),
            Some(Hooked::Basic(name)) => self.print_basic_named(e, &name),
            None => self.print_node(e, exp),
        };
        self.level -= 1;
        s
    }

    /// Records a `ValueError`.
    pub(crate) fn fail(&mut self, msg: &str) {
        if self.error.is_none() {
            self.error = Some(msg.to_string());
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

    /// `parenthesize(e, level, is_neg, strict)`.
    pub fn parenthesize_with(
        &mut self,
        e: &Expr,
        level: u32,
        is_neg: bool,
        strict: bool,
    ) -> String {
        let prec = precedence_traditional(e);
        if is_neg && strict {
            let s = self.print(e);
            return add_parens(&s);
        }
        let s = self.print(e);
        if prec < level || (!strict && prec <= level) {
            add_parens(&s)
        } else {
            s
        }
    }

    /// `parenthesize(e, level)`.
    pub fn parenthesize(&mut self, e: &Expr, level: u32) -> String {
        self.parenthesize_with(e, level, false, false)
    }

    /// `parenthesize(e, level, strict=True)`.
    pub fn parenthesize_strict(&mut self, e: &Expr, level: u32) -> String {
        self.parenthesize_with(e, level, false, true)
    }

    /// `parenthesize_super(s)`: a superscripted string protected before
    /// it is raised to a power.
    pub(crate) fn parenthesize_super(&self, s: &str) -> String {
        if s.contains('^') {
            if self.s.parenthesize_super {
                add_parens(s)
            } else {
                format!("{{{s}}}")
            }
        } else {
            s.to_string()
        }
    }

    /// The separator of list, tuple and set elements: `,` or `;` (with a
    /// comma as the decimal separator).
    pub(crate) fn list_sep(&mut self) -> &'static str {
        match self.s.decimal_separator {
            DecimalSeparator::Period => ",",
            DecimalSeparator::Comma => ";",
            DecimalSeparator::Unknown => {
                self.fail("Unknown Decimal Separator");
                ","
            }
        }
    }

    /// `_deal_with_super_sub(name)`.
    pub(crate) fn name_tex(&self, name: &str, bold: bool) -> String {
        symbols::deal_with_super_sub(name, bold, self.s.disable_split_super_sub)
    }

    /// Prints a node by its class.
    fn print_node(&mut self, e: &Expr, exp: Option<&str>) -> String {
        if e.has_units() {
            use bela_core::dimension::units::{
                offset_view, temperature_difference_value, unit_label,
            };
            if let Some(label) = unit_label(e) {
                return match label {
                    "°C" => r"{}^{\circ}\mathrm{C}".into(),
                    "°F" => r"{}^{\circ}\mathrm{F}".into(),
                    "°R" => r"{}^{\circ}\mathrm{R}".into(),
                    "ΔK" => r"\Delta\mathrm{K}".into(),
                    _ => format!(
                        r"\mathrm{{{}}}",
                        label.replace('μ', r"\mu ").replace('_', r"\_")
                    ),
                };
            }
            if let Some((unit, _, magnitude)) = offset_view(e) {
                return format!(r"{}\,{}", self.print(magnitude), self.print(unit));
            }
            if let Some(value) = temperature_difference_value(e) {
                return self.print(value);
            }
        }
        match e.node() {
            Node::Number(n) => self.print_number(n),
            Node::Special(s) => self.print_special(*s),
            Node::Symbol(_) => self.print_symbol(e, false),
            Node::Str(s) => s.to_string(),
            Node::Add(_) => self.print_add(e, None),
            Node::Mul(_) => self.print_mul(e),
            Node::Pow([b, x]) => self.print_pow(e, b, x),
            Node::Func(..) | Node::Apply(..) => self.print_function(e, exp),
            // An extension class: its printer rules, else the generic form.
            Node::Compound(k @ crate::Compound::Ext(h), a) => {
                if let Some(s) = crate::ext::family(h.family).and_then(|r| r.latex(self, e)) {
                    s
                } else {
                    self.print_compound(e, *k, a, exp)
                }
            }
            Node::Compound(k @ (crate::Compound::Poly | crate::Compound::PurePoly), _) => {
                self.print_poly(e, *k)
            }
            Node::Compound(k, a) => self.print_compound(e, *k, a, exp),
            // A subsystem's class that is a `Function` (`Wavefunction`).
            Node::Opaque(c, a) if c.ext_flags() & bela_core::ext::opaque_flags::FUNCTION != 0 => {
                let name = c.name().to_string();
                self.generic_function(&name, a, exp)
            }
            Node::Opaque(..)
                if let Some(s) = crate::ext::opaque().find_map(|r| r.latex(self, e)) =>
            {
                s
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
                if let Some(r) = crate::indexed::latex(e, |a| self.print(a)) {
                    return r;
                }
                let name = c.name().to_string();
                self.print_class(e, &name, exp)
            }
            // `Node` is `#[non_exhaustive]` outside the kernel; every
            // variant is matched above.
            _ => unreachable!("unmatched Node variant"),
        }
    }

    /// Prints a node with the printer's method for the class `name`.
    fn print_as(&mut self, e: &Expr, name: &str, exp: Option<&str>) -> String {
        match e.node() {
            Node::Opaque(c, _)
                if (name == c.name() || name == "Add" || name == "Mul")
                    && let Some(native) = crate::opaque::native_assoc(e) =>
            {
                self.print_node(&native, exp)
            }
            Node::Opaque(c, _)
                if (name == c.name() || name == "MatrixSymbol")
                    && let Some(matrix) = bela_matrices::expressions::class(e) =>
            {
                self.print_matrix(e, matrix, e.args())
            }
            Node::Opaque(..) => self.print_class(e, name, exp),
            Node::Symbol(_) => self.print_symbol(e, false),
            _ => self.print_node(e, exp),
        }
    }

    /// `_print_<method>(e, **kwargs)` called directly, for the methods
    /// whose behavior doesn't follow from `e`'s class alone.
    fn print_method(&mut self, e: &Expr, method: &str, root: &Root) -> String {
        if matches!(method, "Add" | "Mul")
            && let Some(native) = crate::opaque::native_assoc(e)
        {
            return self.print_method(&native, method, root);
        }
        match (method, e.node()) {
            ("Add", Node::Add(_)) => self.print_add(e, root.order),
            ("Mul", _) => self.print_mul(e),
            ("Symbol" | "MatrixSymbol", _) => self.print_symbol(e, root.bold),
            ("Basic", _) => self.print_basic(e),
            _ => self.print_node(e, root.exp.as_deref()),
        }
    }

    /// `_print_Basic`: `\operatorname{Name}\left(args\right)`, or
    /// `\text{Name}` without arguments.
    pub fn print_basic(&mut self, e: &Expr) -> String {
        let class = crate::order::class_name(e).to_string();
        self.print_basic_named(e, &class)
    }

    /// `_print_Basic` of an instance of the class `class`.
    pub(crate) fn print_basic_named(&mut self, e: &Expr, class: &str) -> String {
        let name = self.name_tex(class, false);
        let args = crate::order::sympy_args(e);
        if args.is_empty() {
            return format!("\\text{{{name}}}");
        }
        let ls: Vec<String> = args.iter().map(|a| self.print(a)).collect();
        format!("\\operatorname{{{name}}}\\left({}\\right)", ls.join(", "))
    }

    /// The named constants and special values (their classes' `_latex`).
    fn print_special(&self, s: Special) -> String {
        match s {
            Special::Pi => r"\pi".into(),
            Special::E if self.native => r"\mathrm{e}".into(),
            Special::ImaginaryUnit if self.native => r"\mathrm{i}".into(),
            Special::E => "e".into(),
            Special::ImaginaryUnit => self.s.imaginary_unit.clone(),
            Special::Infinity => r"\infty".into(),
            Special::NegativeInfinity => r"-\infty".into(),
            Special::ComplexInfinity => r"\tilde{\infty}".into(),
            Special::NaN => r"\text{NaN}".into(),
            Special::EulerGamma => r"\gamma".into(),
            Special::Catalan => "G".into(),
            Special::GoldenRatio => r"\phi".into(),
            Special::TribonacciConstant => r"\text{TribonacciConstant}".into(),
            Special::True => r"\text{True}".into(),
            Special::False => r"\text{False}".into(),
        }
    }

    /// `_print_Symbol(e, style)`: a custom name from `symbol_names`, else
    /// the name with its super- and subscripts.
    pub(crate) fn print_symbol(&self, e: &Expr, bold: bool) -> String {
        if let Some((_, name)) = self.s.symbol_names.iter().find(|(k, _)| k == e) {
            return name.clone();
        }
        let Node::Symbol(s) = e.node() else {
            return crate::order::atom_str(e);
        };
        if let Some(name) = s.scripted_name() {
            return symbols::scripted_name(name);
        }
        self.name_tex(s.name(), bold)
    }

    fn print_number(&mut self, n: &Number) -> String {
        match n {
            Number::Integer(i) => i.to_string(),
            Number::Rational(r) => {
                let (p, q) = (r.numer(), r.denom());
                let (sign, p) = if p.is_negative() {
                    ("- ", p.neg())
                } else {
                    ("", p.clone())
                };
                if self.s.fold_short_frac {
                    format!("{sign}{p} / {q}")
                } else {
                    format!("{sign}\\frac{{{p}}}{{{q}}}")
                }
            }
            Number::Float(f) => self.print_float(f),
        }
    }
}

/// How the root node is printed when a `_print_<method>` of the printer is
/// called directly, with its keyword arguments.
#[derive(Clone, Debug, Default)]
pub struct Root {
    /// The method, when it may differ from the node's own (as
    /// `_print_Mul` of a power).
    pub method: Option<String>,
    /// `exp=`: the printed power the node is raised to.
    pub exp: Option<String>,
    /// `_print_Add(expr, order=...)`.
    pub order: Option<super::PrintOrder>,
    /// `_print_Symbol(expr, style='bold')`.
    pub bold: bool,
}

/// `\left(s\right)` (`_add_parens`).
pub(crate) fn add_parens(s: &str) -> String {
    format!("\\left({s}\\right)")
}

/// `\left( s\right)` (`_add_parens_lspace`).
pub(crate) fn add_parens_lspace(s: &str) -> String {
    format!("\\left( {s}\\right)")
}

/// `LatexPrinter.doprint`'s delimiters: `$...$` inline, `$$...$$` with
/// `itex`, else an `equation` environment.
pub fn wrap_mode(s: &LatexSettings, tex: &str) -> String {
    match s.mode {
        Mode::Plain => tex.to_string(),
        Mode::Inline => format!("${tex}$"),
        _ if s.itex => format!("$${tex}$$"),
        Mode::Equation => format!("\\begin{{equation}}{tex}\\end{{equation}}"),
        Mode::EquationStar => format!("\\begin{{equation*}}{tex}\\end{{equation*}}"),
    }
}

/// `latex(e)` with the default settings.
pub fn to_latex(e: &Expr) -> String {
    LatexPrinter::new(LatexSettings::default()).doprint(e)
}

pub mod slim_pr2;

pub mod slim_pr2_names;
