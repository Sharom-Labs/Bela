//! Printer settings, and the hooks through which a binding takes over
//! printing a node.

use crate::expr::Expr;
use crate::order::MonomialOrder;

/// The printer's `order` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintOrder {
    /// None: `as_ordered_terms()` and `as_ordered_factors()`.
    #[default]
    Default,
    /// A monomial order, and whether it is reversed (`'rev-lex'`).
    Monomial(MonomialOrder, bool),
    /// `'old'`: terms by `Printer._compare_pretty` (see
    /// [`super::order::compare_pretty`]), factors in `args` order.
    Old,
    /// `'none'`: terms and factors in `args` order.
    Unordered,
}

impl PrintOrder {
    /// The order named `name` (None is the default order).
    pub fn from_name(name: Option<&str>) -> Option<PrintOrder> {
        let Some(name) = name else {
            return Some(PrintOrder::Default);
        };
        Some(match name {
            "old" => PrintOrder::Old,
            "none" => PrintOrder::Unordered,
            _ => {
                let (rev, name) = match name.strip_prefix("rev-") {
                    Some(n) => (true, n),
                    None => (false, name),
                };
                PrintOrder::Monomial(MonomialOrder::from_name(name)?, rev)
            }
        })
    }

    /// Whether factors print in `args` order (`order in ('old', 'none')`).
    pub fn args_factors(self) -> bool {
        matches!(self, PrintOrder::Old | PrintOrder::Unordered)
    }
}

/// The settings of SymPy's `StrPrinter`.
#[derive(Clone, Debug)]
pub struct StrSettings {
    pub order: PrintOrder,
    /// `full_prec`: None is "auto" (full precision at the top level only).
    pub full_prec: Option<bool>,
    /// `sympy_integers`: print integers as `S(n)`.
    pub sympy_integers: bool,
    /// `min` and `max`: mpmath's `min_fixed` and `max_fixed`.
    pub min_fixed: Option<i64>,
    pub max_fixed: Option<i64>,
    /// `dps`: the digits floats print with, instead of their precision's.
    pub dps: Option<i64>,
    /// `abbrev`: units by their abbreviations (no native node is a unit).
    pub abbrev: bool,
    /// `perm_cyclic`: permutations in cycle notation (no native node is a
    /// permutation).
    pub perm_cyclic: bool,
    /// `sstrrepr`: Python strings and `Str` print in repr form.
    pub str_repr: bool,
    /// `printmethod == '_sympyrepr'` (`PythonPrinter`): a rational
    /// exponent prints as `Rational(p, q)`, without parentheses.
    pub sympyrepr: bool,
}

impl Default for StrSettings {
    fn default() -> StrSettings {
        StrSettings {
            order: PrintOrder::Default,
            full_prec: None,
            sympy_integers: false,
            min_fixed: None,
            max_fixed: None,
            dps: None,
            abbrev: false,
            perm_cyclic: true,
            str_repr: false,
            sympyrepr: false,
        }
    }
}

/// Prints a node first: a printer subclass's own `_print_<Class>` method
/// or the expression's `_sympystr`. Called with the node and the printer's
/// level while printing it; None leaves the node to the Rust printer.
pub type StrHook<'a> = Box<dyn FnMut(&Expr, u32) -> Option<String> + 'a>;

/// The terms of a sum in the printer's order, for `order='old'` when the
/// binding orders them itself (`Printer._as_ordered_terms`).
pub type TermsHook<'a> = Box<dyn FnMut(&Expr) -> Vec<Expr> + 'a>;
