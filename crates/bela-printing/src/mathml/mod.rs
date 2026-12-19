//! SymPy's MathML printers: `MathMLContentPrinter` and
//! `MathMLPresentationPrinter` (`mathml(e, printer=..., **settings)`).
//!
//! The printers build an XML tree ([`Xml`]) as SymPy's build
//! `xml.dom.minidom` nodes: `doprint` writes it out, and the bindings turn
//! it into minidom nodes where `_print` must return them. A node is
//! printed by the method SymPy's dispatch reaches, the first class of its
//! MRO the printer has a `_print_<Class>` method for ([`tags`]); each node
//! is offered to the [`MathmlHook`] first, through which the bindings call
//! a Python subclass's methods or a class's `_mathml_content` /
//! `_mathml_presentation`.
//!
//! - [`xml`]: the tree and its serialization.
//! - [`settings`]: the printers' settings.
//! - [`tags`]: `mathml_tag`'s tables, the printers' methods, the classes
//!   of a node.
//! - [`content`]: the content printer.
//! - [`presentation`]: the presentation printer.
//!
//! The output follows SymPy 1.14's `sympy/printing/mathml.py` character
//! for character. Copyright (c) SymPy Development Team, BSD-3-Clause (the
//! printing rules).

mod content;
mod presentation;
pub mod settings;
pub mod tags;
pub mod xml;

#[cfg(test)]
mod tests;

use crate::expr::{Expr, Node};

use super::settings::{PrintOrder, TermsHook};
use super::terms_in_order;

pub use settings::{MathmlSettings, MulSymbol};
pub use xml::{Element, Xml, ascii_charrefs};

/// What a [`MathmlHook`] did with a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hooked {
    /// It printed the node.
    Node(Xml),
    /// The node is printed by the printer's own method `method`, as an
    /// instance of a class whose MRO (its own name first) is `mro`.
    As { method: String, mro: Vec<String> },
}

/// Prints a node first: a printer subclass's own `_print_<Class>` method
/// or the expression's `printmethod`. Called with the node and the
/// printer's level; None leaves the node to the Rust printer.
pub type MathmlHook<'a> = Box<dyn FnMut(&Expr, u32) -> Option<Hooked> + 'a>;

/// An error SymPy's printers raise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MathmlError {
    Value(String),
    Type(String),
}

/// How the root node is printed when a `_print_<method>` of the printer is
/// called directly, with its keyword arguments.
#[derive(Clone, Debug, Default)]
pub struct Root {
    /// The method called.
    pub method: Option<String>,
    /// `_print_Add(expr, order=...)`.
    pub order: Option<PrintOrder>,
    /// `_print_Symbol(sym, style='bold')`.
    pub bold: bool,
}

/// SymPy's MathML printers, with their settings and hooks.
pub struct MathmlPrinter<'a> {
    presentation: bool,
    /// SymPy's `_print_level`.
    level: i64,
    s: MathmlSettings,
    hook: Option<MathmlHook<'a>>,
    /// Don't call the hook for the next node.
    skip_hook: bool,
    terms_hook: Option<TermsHook<'a>>,
    error: Option<MathmlError>,
    /// A node printed for Python's dispatch, with its classes.
    given: Vec<(Expr, Vec<String>)>,
}

impl<'a> MathmlPrinter<'a> {
    /// The content printer (or with `presentation`, the presentation
    /// printer).
    pub fn new(presentation: bool, s: MathmlSettings) -> MathmlPrinter<'a> {
        MathmlPrinter {
            presentation,
            level: 0,
            s,
            hook: None,
            skip_hook: false,
            terms_hook: None,
            error: None,
            given: Vec::new(),
        }
    }

    /// The printer's settings.
    pub fn settings(&self) -> &MathmlSettings {
        &self.s
    }

    /// Print through `hook` first (see [`MathmlHook`]).
    pub fn set_hook(&mut self, hook: MathmlHook<'a>) {
        self.hook = Some(hook);
    }

    /// Order the terms of sums with `hook` instead of by the `order`
    /// setting.
    pub fn set_terms_hook(&mut self, hook: TermsHook<'a>) {
        self.terms_hook = Some(hook);
    }

    /// The error printing raised, if any.
    pub fn take_error(&mut self) -> Option<MathmlError> {
        self.error.take()
    }

    /// `_print(e)` from a method running at `level`; with `skip_root`, the
    /// hook isn't consulted for `e` itself.
    pub fn print_at(&mut self, e: &Expr, level: i64, skip_root: bool) -> Xml {
        self.print_root(e, level, skip_root, &Root::default())
    }

    /// `_print_<method>(e, **kwargs)` called directly from a method running
    /// at `level`.
    pub fn print_root(&mut self, e: &Expr, level: i64, skip_root: bool, root: &Root) -> Xml {
        self.level = level + 1;
        self.skip_hook = skip_root;
        let x = match self.call_hook(e) {
            Some(Hooked::Node(x)) => x,
            Some(Hooked::As { method, mro }) => self.print_given(e, &method, mro),
            None => match &root.method {
                Some(m) => self.print_method(e, m, root),
                None => self.print_node(e),
            },
        };
        self.level -= 1;
        self.skip_hook = false;
        x
    }

    /// `_print_<method>(e)` of a node of a Python class with the MRO
    /// `mro`.
    pub fn print_given(&mut self, e: &Expr, method: &str, mro: Vec<String>) -> Xml {
        self.given.push((e.clone(), mro));
        let x = self.print_method(e, method, &Root::default());
        self.given.pop();
        x
    }

    /// `doprint(e)`: the XML, its non-ASCII characters as character
    /// references.
    pub fn doprint(&mut self, e: &Expr) -> String {
        ascii_charrefs(&self.print_at(e, 0, false).to_xml())
    }

    fn call_hook(&mut self, e: &Expr) -> Option<Hooked> {
        if std::mem::take(&mut self.skip_hook) {
            return None;
        }
        let level = self.level.max(0) as u32;
        self.hook.as_mut().and_then(|h| h(e, level))
    }

    /// `_print(e)`.
    pub(crate) fn print(&mut self, e: &Expr) -> Xml {
        crate::recursion::nested_n_or(
            crate::recursion::PRINT_WEIGHT,
            || Xml::el("mrow"),
            || self.print_guarded(e),
        )
    }

    fn print_guarded(&mut self, e: &Expr) -> Xml {
        self.level += 1;
        let x = match self.call_hook(e) {
            Some(Hooked::Node(x)) => x,
            Some(Hooked::As { method, mro }) => self.print_given(e, &method, mro),
            None => self.print_node(e),
        };
        self.level -= 1;
        x
    }

    /// Records an error (the first one raised).
    pub(crate) fn fail(&mut self, err: MathmlError) {
        if self.error.is_none() {
            self.error = Some(err);
        }
    }

    /// The terms of a sum in the printer's order (`_as_ordered_terms`).
    pub(crate) fn terms(&mut self, e: &Expr, order: Option<PrintOrder>) -> Vec<Expr> {
        if order.is_none()
            && let Some(h) = self.terms_hook.as_mut()
        {
            return h(e);
        }
        let order = order.unwrap_or(self.s.order);
        let terms = terms_in_order(e, order);
        // A `MatAdd` or `VectorAdd` is an `Add` too: its terms in `args`
        // order, or by `_compare_pretty`.
        let add_like = matches!(e.node(), Node::Compound(..)) && tags::mro(e).contains(&"Add");
        if add_like && terms.len() == 1 && &terms[0] == e && !e.args().is_empty() {
            let mut args = crate::order::sympy_args(e);
            if order == PrintOrder::Old {
                args.sort_by(crate::display::order::compare_pretty);
            }
            return args;
        }
        terms
    }

    /// The classes of `e` (its own first), as Python sees them.
    fn classes(&self, e: &Expr) -> Vec<String> {
        if let Some((_, mro)) = self.given.iter().rev().find(|(g, _)| g == e) {
            return mro.clone();
        }
        let name = crate::order::class_name(e).to_string();
        let mut m = vec![name];
        m.extend(tags::mro(e).iter().map(|s| s.to_string()));
        m
    }

    /// `mathml_tag(e)`.
    pub(crate) fn tag(&mut self, e: &Expr) -> String {
        let classes = self.classes(e);
        let names: Vec<&str> = classes.iter().map(String::as_str).collect();
        match tags::tag_from_mro(self.presentation, names[0], &names[1..], &self.s) {
            Some(t) => t,
            None => {
                self.fail(MathmlError::Type(String::new()));
                String::new()
            }
        }
    }

    /// Prints a node by the method SymPy's dispatch reaches.
    fn print_node(&mut self, e: &Expr) -> Xml {
        let mro = tags::mro(e);
        let method = tags::method_of(self.presentation, &mro).to_string();
        self.print_method(e, &method, &Root::default())
    }

    /// Whether `_print(e)` would call `_print_Mul(e)` (printing a product
    /// of one factor that way would never end).
    pub(crate) fn dispatches_to_mul(&self, e: &Expr) -> bool {
        tags::method_of(self.presentation, &tags::mro(e)) == "Mul"
    }

    /// `_print_<method>(e, **kwargs)`.
    fn print_method(&mut self, e: &Expr, method: &str, root: &Root) -> Xml {
        if self.presentation {
            self.presentation_method(e, method, root)
        } else {
            self.content_method(e, method, root)
        }
    }

    /// `_print(int)`: `<cn>` or `<mn>`.
    pub(crate) fn print_int(&self, n: impl std::fmt::Display) -> Xml {
        let tag = if self.presentation { "mn" } else { "cn" };
        Xml::leaf(tag, &n.to_string())
    }

    /// The name, superscripts and subscripts of a symbol's name, Greek
    /// letter names as the letters (`_split_super_sub` and `translate`).
    pub(crate) fn split_name(&self, name: &str) -> (String, Vec<String>, Vec<String>) {
        let (n, sup, sub) = if self.s.disable_split_super_sub {
            (name.to_string(), Vec::new(), Vec::new())
        } else {
            super::conventions::split_super_sub(name)
        };
        let tr = |s: &str| {
            super::pretty::symbology::tables::greek(s)
                .map(str::to_string)
                .unwrap_or_else(|| s.to_string())
        };
        (
            tr(&n),
            sup.iter().map(|s| tr(s)).collect(),
            sub.iter().map(|s| tr(s)).collect(),
        )
    }
}

/// The name of a symbol-like node (`sym.name`).
pub(crate) fn name_of(e: &Expr) -> String {
    match e.node() {
        Node::Symbol(s) => s.name().to_string(),
        Node::Str(s) => s.to_string(),
        _ => match e.args().first().map(Expr::node) {
            Some(Node::Str(s)) => s.to_string(),
            _ => crate::display::to_str(e),
        },
    }
}

/// `mathml(e, printer)` with the default settings.
pub fn to_mathml(e: &Expr, presentation: bool) -> String {
    MathmlPrinter::new(presentation, MathmlSettings::default()).doprint(e)
}

/// Presentation MathML safe to embed in HTML (notebook display): the
/// dialect's text nodes are written raw, as SymPy's printer writes them, so
/// an operator such as `<` would start a tag. Entity references stay.
pub fn to_html_mathml(e: &Expr) -> String {
    escape_text_angles(&to_mathml(e, true))
}

/// Escape `<` and `>` that are text, not markup, in raw XML output.
fn escape_text_angles(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut in_tag = false;
    let mut chars = xml.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' if !in_tag => {
                if chars.peek().is_some_and(|next| {
                    next.is_ascii_alphabetic() || matches!(*next, '/' | '!' | '?')
                }) {
                    in_tag = true;
                    out.push('<');
                } else {
                    out.push_str("&lt;");
                }
            }
            '>' if in_tag => {
                in_tag = false;
                out.push('>');
            }
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

pub mod slim_pr2;
