//! SymPy's code printers: `CodePrinter` and the printers derived from it
//! (`pycode`, `lambdarepr`, the NumPy family, ...).
//!
//! A printer is a [`Class`] of SymPy's printer hierarchy. Each node is
//! printed as `Printer._print` would: the first class of its MRO (see
//! [`mro`]) that the printer's class chain has a `_print_<name>` method
//! for picks the method (see [`classes`]), and [`CodePrinter::call`] runs
//! it. Methods inherited from `StrPrinter` print through the Rust str
//! printer, with the node's children printed back through the code
//! printer (see [`fallback`]).
//!
//! - [`settings`]: the settings and instance tables.
//! - [`base`]: `CodePrinter`'s own methods (functions, number symbols,
//!   logic, products, the unsupported classes).
//! - [`doprint`]: `doprint` (assignments, the header comments and constant
//!   declarations, the language's code formatting).
//! - [`python`]: the Python code printers.
//!
//! Each node is first offered to the [`CodeHook`], through which the
//! bindings call a Python subclass's methods and objects' `printmethod`.
//!
//! The output follows SymPy 1.14's printers character for character.
//! Copyright (c) SymPy Development Team, BSD-3-Clause (the printing
//! rules).

pub mod api;
mod array;
mod base;
pub mod c;
pub mod classes;
pub mod codegen;
mod doprint;
mod fallback;
pub mod fortran;
pub mod glsl;
pub mod indexed;
pub mod js;
pub mod maple;
pub mod mathematica;
pub mod matlab;
use bela_printing::mro;
mod names;
pub mod pyprinter;
pub mod python;
pub mod r;
pub mod rust;
pub mod settings;
pub mod slim_pr1;
mod table;
mod text;

#[cfg(test)]
mod tests;

use crate::expr::{Expr, Func, Node};

pub use classes::{Class, resolve};
pub use settings::{CodeSettings, Known};

/// Why printing failed, as the exception SymPy raises.
#[derive(Clone, Debug)]
pub enum PrintError {
    /// `PrintMethodNotImplementedError` for `expr` (with `strict`);
    /// `method` is the missing `_print_Derivative_<f>` method, if that is
    /// what's missing.
    NotSupported { expr: Expr, method: Option<String> },
    /// `AssignmentError(msg)`.
    Assignment(String),
    /// Upstream invalid storage-order refusal.
    UnboundLocal(String),
    /// `KeyError(key)`.
    Key(String),
    /// `KeyError(expr)`, from a table of expressions.
    KeyObject(Expr),
    /// `AttributeError`: the printer has no `_print_<name>`.
    NoMethod(String),
    /// `ValueError(msg)`.
    Value(String),
    /// `TypeError(msg)`.
    Type(String),
    /// `NotImplementedError(msg)`.
    NotImplemented(String),
    /// `ValueError` from `_print_Derivative` for a function with non-symbol
    /// arguments.
    DerivativeArgs,
    /// A printer exceeded its native recursion budget.
    Recursion,
    /// `IndexError(msg)`.
    Index(String),
    /// An exception from the [`CodeHook`], kept by the caller.
    Hook,
    /// Anything else.
    Other(crate::Error),
}

impl From<crate::Error> for PrintError {
    fn from(e: crate::Error) -> Self {
        PrintError::Other(e)
    }
}

pub type R<T> = std::result::Result<T, PrintError>;

/// A value to print: an expression, a container, or one of the code
/// nodes `doprint` builds.
#[derive(Clone, Debug)]
pub enum Item {
    Expr(Expr),
    /// A Python `str`.
    Str(String),
    /// A Python `list` (`_print_list`).
    PyList(Vec<Item>),
    /// A Python `tuple` (`_print_tuple`).
    PyTuple(Vec<Item>),
    /// `codegen.abstract_nodes.List`, a converted Python list.
    List(Vec<Item>),
    /// A dict (`Dict`), printed with its keys sorted.
    Dict(Vec<(Expr, Item)>),
    /// `Assignment(lhs, rhs)`.
    Assign(Box<Item>, Box<Item>),
    /// `CodeBlock(*items)`.
    Block(Vec<Item>),
    /// A `Piecewise` whose pieces may be assignments.
    Piecewise(Vec<(Item, Expr)>),
}

impl Item {
    /// The class name `_print` dispatches the item on.
    pub fn class_name(&self) -> &str {
        match self {
            Item::Expr(e) => crate::order::class_name(e),
            Item::Str(_) => "str",
            Item::PyList(_) => "list",
            Item::PyTuple(_) => "tuple",
            Item::List(_) => "List",
            Item::Dict(_) => "Dict",
            Item::Assign(..) => "Assignment",
            Item::Block(_) => "CodeBlock",
            Item::Piecewise(_) => "Piecewise",
        }
    }

    /// The MRO class names of the item.
    fn mro(&self) -> Vec<&'static str> {
        match self {
            Item::Expr(e) => mro::mro(e),
            Item::Str(_) => vec!["str"],
            Item::PyList(_) => vec!["list"],
            Item::PyTuple(_) => vec!["tuple"],
            Item::List(_) => vec!["List", "Tuple", "Basic"],
            Item::Dict(_) => vec!["Dict", "Basic"],
            Item::Assign(..) => vec!["Assignment", "AssignmentBase", "CodegenAST", "Basic"],
            Item::Block(_) => vec!["CodeBlock", "CodegenAST", "Basic"],
            Item::Piecewise(_) => mro::mro_of_func(crate::Func::Piecewise),
        }
    }
}

/// What the [`CodeHook`] is asked.
#[derive(Clone, Copy, Debug)]
pub enum Ask<'s> {
    /// Print the node with a Python method, if one prints it.
    Node,
    /// `_print_Derivative_<f>(args, orders)`: the method's name.
    Derivative(&'s str),
    /// Print the function with its conditional entry of
    /// `known_functions[name]`; None when no entry applies.
    Known(&'s str),
    /// Print the function inline through its `_imp_`, if that is a
    /// `Lambda`.
    Implemented,
    /// `NumExprPrinter`'s: the function's `_imp_` (any callable) applied
    /// to its arguments, printed in parentheses.
    ImplementedAny,
    /// Call the Python override of `_print_<name>`, if there is one.
    Method(&'s str),
    /// The name of the function a conditional `known_functions[name]`
    /// entry picks for the node; None when no condition holds.
    Choose(&'s str),
    /// The method and call style a conditional `known_functions[name]`
    /// entry of the Rust printer picks, as `"<style>\t<method>"` (`""`
    /// for None); None for the class's own entry.
    Styled(&'s str),
    /// The printer's `emptyPrinter`, if a subclass overrides it.
    Empty,
}

/// Prints a node in place of the Rust printer: called with the node, the
/// printer's level and what is asked. `Ok(None)` leaves it to Rust.
pub type CodeHook<'a> = Box<dyn FnMut(&Expr, u32, Ask<'_>) -> R<Option<String>> + 'a>;

/// What printing recorded on the printer.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// `module_imports`, as `(module, name)` pairs in order.
    pub imports: Vec<(String, String)>,
    /// `_not_supported`.
    pub not_supported: Vec<Expr>,
    /// `_number_symbols`: `(constant, value)`.
    pub number_symbols: Vec<(Expr, Expr)>,
    /// The C printers' `headers`, `libraries` and `macros`.
    pub headers: Vec<String>,
    pub libraries: Vec<String>,
    pub macros: Vec<String>,
    /// The Fortran printer's `mangled_symbols` and `used_name`, which
    /// persist across its calls (the bindings load and store them).
    pub mangled: Vec<(Expr, Expr)>,
    /// The Fortran printer's `module_uses`, as `(module, name)` pairs.
    pub module_uses: Vec<(String, String)>,
    /// `PythonPrinter`'s `symbols` and `functions`.
    pub symbols: Vec<String>,
    pub functions: Vec<String>,
    pub used_names: Vec<String>,
}

impl State {
    /// Adds `item` to a set kept as a list.
    pub(crate) fn add(set: &mut Vec<String>, item: &str) {
        if !set.iter().any(|s| s == item) {
            set.push(item.to_string());
        }
    }
}

/// How the root is printed when Python calls a `_print_<name>` method
/// directly.
#[derive(Clone, Debug, Default)]
pub struct Root {
    /// The method called, when it may differ from the node's own.
    pub method: Option<String>,
    /// `_print_Pow(expr, rational=True)`.
    pub rational: bool,
}

/// A SymPy code printer.
pub struct CodePrinter<'a> {
    pub class: Class,
    pub(crate) s: CodeSettings,
    /// SymPy's `_print_level`.
    pub(crate) level: i64,
    pub(crate) state: State,
    hook: Option<CodeHook<'a>>,
    pub(crate) indexed_hook: Option<indexed::Hook<'a>>,
    pub skip_indexed_method: Option<indexed::Method>,
    /// Don't call the hook for the next node (the method that called back
    /// is printing it).
    skip_hook: bool,
    /// Print the next power with `rational=True`.
    pub(crate) rational: bool,
    /// The current Rust arithmetic expression is a floating-point receiver.
    pub(crate) rust_float_arithmetic: bool,
    /// The Fortran printer's `_context['result_name']` (the name a
    /// `Return` assigns to).
    pub(crate) result_name: Option<String>,
    /// Nested `print` calls of this printer (see [`MAX_PRINT_DEPTH`]).
    depth: u32,
}

/// The nesting of `_print` calls at which SymPy's printers exceed Python's
/// default recursion limit (1000 frames, about three per level).
const MAX_PRINT_DEPTH: u32 = 300;

impl<'a> CodePrinter<'a> {
    pub fn new(class: Class, settings: CodeSettings) -> CodePrinter<'a> {
        CodePrinter {
            class,
            s: settings,
            level: 0,
            state: State::default(),
            hook: None,
            indexed_hook: None,
            skip_indexed_method: None,
            skip_hook: false,
            depth: 0,
            rational: false,
            rust_float_arithmetic: false,
            result_name: None,
        }
    }

    /// The printer for `class` with its default settings and tables.
    pub fn with_defaults(class: Class) -> CodePrinter<'a> {
        CodePrinter::new(class, defaults(class))
    }

    /// Print through `hook` first (see [`CodeHook`]).
    pub fn set_hook(&mut self, hook: CodeHook<'a>) {
        self.hook = Some(hook);
    }

    pub fn set_indexed_hook(&mut self, hook: indexed::Hook<'a>) {
        self.indexed_hook = Some(hook);
    }

    pub fn settings(&self) -> &CodeSettings {
        &self.s
    }

    pub fn settings_mut(&mut self) -> &mut CodeSettings {
        &mut self.s
    }

    /// What printing recorded.
    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut State {
        &mut self.state
    }

    pub fn take_state(&mut self) -> State {
        std::mem::take(&mut self.state)
    }

    /// `self._print(item)` (or `self._print_<root.method>(item)`) from a
    /// method running at `level`; with `skip_root` the hook isn't
    /// consulted for the item itself.
    pub fn print_root(
        &mut self,
        item: &Item,
        level: i64,
        skip_root: bool,
        root: &Root,
    ) -> R<String> {
        self.level = level;
        self.skip_hook = skip_root;
        self.rational = root.rational;
        let r = match (&root.method, item) {
            (Some(m), Item::Expr(e)) => {
                // Python called the method itself: Rust's, not an override.
                self.level += 1;
                self.skip_hook = false;
                let r = self.call_own(m, e);
                self.level -= 1;
                r
            }
            _ => self.print_item(item),
        };
        self.skip_hook = false;
        self.rational = false;
        r
    }

    /// `_print(e)`: one level deeper, through the hook first.
    pub fn print(&mut self, e: &Expr) -> R<String> {
        // SymPy's printing recursion runs into Python's recursion limit
        // (a printer whose rewrite of a function prints the function
        // again, as `ccode(SingularityFunction(x, a, n))`): a
        // `RecursionError` rather than exhausting the native stack.
        if self.depth >= MAX_PRINT_DEPTH {
            return Err(PrintError::Recursion);
        }
        self.level += 1;
        self.depth += 1;
        let r = match self.call_hook(e, Ask::Node) {
            Ok(Some(s)) => Ok(s),
            Ok(None) => self.dispatch(e),
            Err(err) => Err(err),
        };
        self.depth -= 1;
        self.level -= 1;
        r
    }

    /// `_print(item)`.
    pub(crate) fn print_item(&mut self, item: &Item) -> R<String> {
        match item {
            Item::Expr(e) => self.print(e),
            _ => {
                self.level += 1;
                let r = self.dispatch_item(item);
                self.level -= 1;
                r
            }
        }
    }

    pub(crate) fn call_hook(&mut self, e: &Expr, ask: Ask<'_>) -> R<Option<String>> {
        if matches!(ask, Ask::Node) && std::mem::take(&mut self.skip_hook) {
            return Ok(None);
        }
        let level = self.level.max(0) as u32;
        match self.hook.as_mut() {
            Some(h) => h(e, level, ask),
            None => Ok(None),
        }
    }

    /// Whether a hook is set (Python code may print some node).
    pub(crate) fn hooked(&self) -> bool {
        self.hook.is_some()
    }

    /// `Printer._print`'s choice of method for `e`, and its result.
    fn dispatch(&mut self, e: &Expr) -> R<String> {
        if python::is_python(self.class) && crate::ext::polys::is_rootof(e) {
            return python::rootof(self, e);
        }
        // `FFunction._fcode`, the printmethod of the Fortran functions.
        if self.class.family() == classes::Family::Fortran
            && let Some(r) = codegen::fortran_printmethod(self, e)
        {
            return r;
        }
        // A `Dict` prints by `_print_Dict` (`StrPrinter`'s for the code
        // printers) over its items.
        if let crate::expr::Node::Opaque(c, _) = e.node()
            && c.name() == "Dict"
        {
            let kv = e
                .args()
                .iter()
                .filter_map(|p| match p.args() {
                    [k, v] => Some((k.clone(), Item::Expr(v.clone()))),
                    _ => None,
                })
                .collect();
            return self.dispatch_item(&Item::Dict(kv));
        }
        for name in mro::mro(e) {
            if let Some(c) = resolve(self.class, name) {
                return self.call(c, name, e);
            }
        }
        self.empty_printer(e)
    }

    fn dispatch_item(&mut self, item: &Item) -> R<String> {
        if self.class == Class::PyPrinter
            && let Item::Str(s) = item
        {
            return Ok(crate::display::strings::py_str_repr(s));
        }
        for name in item.mro() {
            if let Some(c) = resolve(self.class, name) {
                return self.call_item(c, name, item);
            }
        }
        match item {
            Item::Str(s) => Ok(s.clone()),
            _ => Err(PrintError::NotImplemented(format!(
                "no printer method for {}",
                item.class_name()
            ))),
        }
    }

    /// `self._print_<name>(e)`, the method defined by `class`.
    pub(crate) fn call(&mut self, class: Class, name: &str, e: &Expr) -> R<String> {
        use classes::Family as F;
        if class.family() != F::Repr
            && matches!(name, "Add" | "Mul")
            && let Some(native) = crate::opaque::native_assoc(e)
        {
            return self.call(class, name, &native);
        }
        if let Some(result) = self.indexed_access(name, e) {
            return result;
        }
        if let Some(result) = codegen::call(self, class, name, e) {
            return result;
        }
        match class.family() {
            F::Matlab => matlab::call(self, name, e),
            F::Fortran => fortran::call(self, name, e),
            F::Js => js::call(self, name, e),
            F::R => r::call(self, name, e),
            F::Rust => rust::call(self, name, e),
            F::Maple => maple::call(self, name, e),
            F::Glsl => glsl::call(self, name, e),
            F::Mathematica => mathematica::call(self, name, e),
            F::PyPrinter => pyprinter::call(self, name, e),
            F::Repr => self.repr_method(name, e),
            F::C => c::call(self, class, name, e).unwrap_or_else(|| self.not_supported(e)),
            F::Python => {
                python::call(self, class, name, e).unwrap_or_else(|| self.not_supported(e))
            }
            F::Base if class == Class::Str => self.str_method(name, e),
            _ => base::call(self, name, e),
        }
    }

    /// `self._print_<name>(item)` for a container, looked up on the
    /// printer.
    pub(crate) fn call_item_named(&mut self, name: &str, item: &Item) -> R<String> {
        match resolve(self.class, name) {
            Some(c) => self.call_item(c, name, item),
            None => Err(PrintError::NoMethod(name.to_string())),
        }
    }

    /// `self._print_<name>(item)` for a container or code node.
    pub(crate) fn call_item(&mut self, class: Class, name: &str, item: &Item) -> R<String> {
        use classes::Family as F;
        let own = match class.family() {
            F::Matlab => matlab::call_item(self, name, item),
            F::Fortran => match item {
                Item::Piecewise(pairs) => Some(fortran::piecewise(self, pairs)),
                _ => None,
            },
            F::Js => js::call_item(self, name, item),
            F::R => r::call_item(self, name, item),
            F::Rust => rust::call_item(self, name, item),
            F::Maple => maple::call_item(self, name, item),
            F::Glsl => glsl::call_item(self, name, item),
            F::Mathematica => mathematica::call_item(self, name, item),
            F::C => c::call_item(self, class, name, item),
            F::Python => python::call_item(self, class, name, item),
            _ => None,
        };
        match own {
            Some(r) => r,
            None => doprint::call_item(self, name, item),
        }
    }

    /// `self._print_<name>(e)`, looked up on the printer (a Python
    /// override first).
    pub(crate) fn call_named(&mut self, name: &str, e: &Expr) -> R<String> {
        if self.hooked()
            && let Some(s) = self.call_hook(e, Ask::Method(name))?
        {
            return Ok(s);
        }
        self.call_own(name, e)
    }

    /// The printer class's own `_print_<name>(e)`.
    pub(crate) fn call_own(&mut self, name: &str, e: &Expr) -> R<String> {
        match resolve(self.class, name) {
            Some(c) => self.call(c, name, e),
            None => Err(PrintError::NoMethod(name.to_string())),
        }
    }

    /// `emptyPrinter(e)`: `str(e)`.
    pub(crate) fn empty_printer(&mut self, e: &Expr) -> R<String> {
        if self.hooked()
            && let Some(s) = self.call_hook(e, Ask::Empty)?
        {
            return Ok(s);
        }
        if matches!(
            self.class.family(),
            classes::Family::Repr | classes::Family::PyPrinter
        ) {
            // `ReprPrinter.emptyPrinter`: `Class(args)`.
            return self.repr_method("Basic", e);
        }
        Ok(crate::display::to_str(e))
    }

    /// `parenthesize(e, level)` (with `strict=False`).
    pub(crate) fn parenthesize(&mut self, e: &Expr, level: u32) -> R<String> {
        self.parenthesize_impl(e, level, false)
    }

    /// `parenthesize(e, level, strict=True)`.
    pub(crate) fn parenthesize_strict(&mut self, e: &Expr, level: u32) -> R<String> {
        self.parenthesize_impl(e, level, true)
    }

    fn parenthesize_impl(&mut self, e: &Expr, level: u32, strict: bool) -> R<String> {
        let evaluated;
        let e = if self.class.family() == classes::Family::Fortran {
            evaluated = fortran::precedence_form(e, self.s.precision)?;
            &evaluated
        } else {
            e
        };
        let s = self.print(e)?;
        let precedence = if matches!(e.node(), Node::Func(Func::Frac, _)) && s.ends_with(" % 1") {
            // Printed as the remainder `x % 1`, not as a call.
            crate::display::precedence::MUL
        } else {
            crate::display::precedence(e)
        };
        Ok(if precedence < level || (!strict && precedence == level) {
            format!("({s})")
        } else {
            s
        })
    }

    /// The arguments printed and joined with `sep`.
    pub fn print_args(&mut self, args: &[Expr], sep: &str) -> R<String> {
        let parts: R<Vec<String>> = args.iter().map(|a| self.print(a)).collect();
        Ok(parts?.join(sep))
    }

    /// `_module_format(fqn)`.
    pub fn module_format(&mut self, fqn: &str) -> String {
        let parts: Vec<&str> = fqn.split('.').collect();
        if parts.len() > 1 {
            let pair = (
                parts[..parts.len() - 1].join("."),
                parts[parts.len() - 1].to_string(),
            );
            if !self.state.imports.contains(&pair) {
                self.state.imports.push(pair);
            }
        }
        if self.s.fully_qualified_modules {
            fqn.to_string()
        } else {
            let s = fqn.split('(').next().unwrap_or("");
            let s = s.split('[').next().unwrap_or("");
            s.rsplit('.').next().unwrap_or("").to_string()
        }
    }

    /// `_print_not_supported(e)`.
    pub(crate) fn not_supported(&mut self, e: &Expr) -> R<String> {
        if let Some(test) = integer_test(e) {
            return self.print(&test);
        }
        if self.s.strict {
            return Err(PrintError::NotSupported {
                expr: e.clone(),
                method: None,
            });
        }
        if !self.state.not_supported.contains(e) {
            self.state.not_supported.push(e.clone());
        }
        self.empty_printer(e)
    }
}

/// `Contains(x, S)` for the integers, or those from 0 or 1 on, as a
/// comparison, which every language has.
fn integer_test(e: &Expr) -> Option<Expr> {
    use crate::expr::Compound;
    let Node::Compound(Compound::Contains, args) = e.node() else {
        return None;
    };
    let from = match args[1].node() {
        Node::Compound(Compound::Integers, _) => None,
        Node::Compound(Compound::Naturals0, _) => Some(0),
        Node::Compound(Compound::Naturals, _) => Some(1),
        _ => return None,
    };
    let c = e.context();
    let x = &args[0];
    let rest = c.func_(Func::Mod, vec![x.clone(), c.one()]);
    let mut all = vec![c.relational(Compound::Equality, &rest, &c.zero()).ok()?];
    if let Some(from) = from {
        all.push(c.relational(Compound::GreaterThan, x, &c.int(from)).ok()?);
    }
    c.and_or(true, all).ok()
}

/// A value of a printer's `_default_settings`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingValue {
    None,
    Bool(bool),
    Int(i64),
    Str(&'static str),
    /// `{}`.
    EmptyDict,
    /// `set()`.
    EmptySet,
}

/// The class's additions to `CodePrinter._default_settings`, for the
/// printers whose settings are plain data.
pub fn default_settings(class: Class) -> Vec<(&'static str, SettingValue)> {
    use SettingValue::*;
    match class.family() {
        classes::Family::Matlab => vec![
            ("precision", Int(17)),
            ("user_functions", EmptyDict),
            ("contract", Bool(true)),
            ("inline", Bool(true)),
        ],
        classes::Family::Js => vec![
            ("precision", Int(17)),
            ("user_functions", EmptyDict),
            ("contract", Bool(true)),
        ],
        classes::Family::Glsl => vec![
            ("use_operators", Bool(true)),
            ("zero", Int(0)),
            ("mat_nested", Bool(false)),
            ("mat_separator", Str(",\n")),
            ("mat_transpose", Bool(false)),
            ("array_type", Str("float")),
            ("glsl_types", Bool(true)),
            ("precision", Int(9)),
            ("user_functions", EmptyDict),
            ("contract", Bool(true)),
        ],
        classes::Family::Mathematica => vec![("precision", Int(15)), ("user_functions", EmptyDict)],
        classes::Family::Maple => vec![
            ("inline", Bool(true)),
            ("allow_unknown_functions", Bool(true)),
        ],
        classes::Family::R => vec![
            ("precision", Int(15)),
            ("user_functions", EmptyDict),
            ("contract", Bool(true)),
            ("dereference", EmptySet),
        ],
        classes::Family::Rust => vec![
            ("precision", Int(17)),
            ("user_functions", EmptyDict),
            ("contract", Bool(true)),
            ("dereference", EmptySet),
        ],
        _ => Vec::new(),
    }
}

/// The printer's `language` and `printmethod`, for the printers whose
/// class attributes are plain data.
pub fn language_and_printmethod(class: Class) -> Option<(&'static str, &'static str)> {
    match class.family() {
        classes::Family::Matlab => Some((matlab::language(class), matlab::printmethod(class))),
        classes::Family::Js => Some(("JavaScript", "_javascript")),
        classes::Family::R => Some(("R", "_rcode")),
        classes::Family::Rust => Some(("Rust", "_rust_code")),
        classes::Family::Maple => Some(("maple", "_maple")),
        classes::Family::Glsl => Some(("GLSL", "_glsl")),
        classes::Family::Mathematica => Some(("Wolfram Language", "_mcode")),
        _ => None,
    }
}

/// The default settings and tables of a printer of `class`, as its
/// `__init__` sets them up without arguments.
///
/// Built once per class and thread: a C-family printer's type tables
/// evaluate `decimal_dig` numerically, which dominated every printer
/// call that reads its settings (`doprint`, `_get_comment`, ...).
pub fn defaults(class: Class) -> CodeSettings {
    thread_local! {
        static DEFAULTS: std::cell::RefCell<std::collections::HashMap<Class, CodeSettings>> =
            std::cell::RefCell::default();
    }
    if let Some(s) = DEFAULTS.with(|d| d.borrow().get(&class).cloned()) {
        return s;
    }
    let s = build_defaults(class);
    DEFAULTS.with(|d| d.borrow_mut().insert(class, s.clone()));
    s
}

fn build_defaults(class: Class) -> CodeSettings {
    let mut s = CodeSettings::default();
    match class.family() {
        classes::Family::Python => python::init_defaults(class, &mut s),
        classes::Family::C => c::init_defaults(class, &mut s),
        classes::Family::Fortran => fortran::init_defaults(&mut s),
        classes::Family::Matlab => matlab::init_defaults(class, &mut s),
        classes::Family::Js => js::init_defaults(&mut s),
        classes::Family::R => r::init_defaults(&mut s),
        classes::Family::Rust => rust::init_defaults(&mut s),
        classes::Family::Maple => maple::init_defaults(&mut s),
        classes::Family::Glsl => glsl::init_defaults(&mut s),
        classes::Family::Mathematica => mathematica::init_defaults(&mut s),
        _ => {}
    }
    s
}
