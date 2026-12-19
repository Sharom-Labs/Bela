//! SymPy's `ReprPrinter`: `srepr(e)`, the expression as the Python code
//! that builds it.
//!
//! The output follows SymPy 1.14's `sympy/printing/repr.py`. Copyright (c)
//! SymPy Development Team, BSD-3-Clause (the printing rules).

use crate::build::num::Coeff;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;

use super::float::float_repr;
use super::settings::{PrintOrder, StrHook, TermsHook};
use super::str::pargs;
use super::strings::py_str_repr;
use super::{terms_in_order, to_str};

/// SymPy's `ReprPrinter` (`srepr`), with its `order` setting.
pub struct ReprPrinter<'a> {
    order: PrintOrder,
    hook: Option<StrHook<'a>>,
    skip_hook: bool,
    terms_hook: Option<TermsHook<'a>>,
    /// SymPy's `_context['indent_level']` (see the codegen classes).
    pub indent_level: i64,
}

impl<'a> ReprPrinter<'a> {
    pub fn new(order: PrintOrder) -> ReprPrinter<'a> {
        ReprPrinter {
            order,
            hook: None,
            skip_hook: false,
            terms_hook: None,
            indent_level: 0,
        }
    }

    /// Print through `hook` first (see [`StrHook`]; the level is always 0).
    pub fn set_hook(&mut self, hook: StrHook<'a>) {
        self.hook = Some(hook);
    }

    /// Order the terms of sums with `hook` (a printer subclass's own
    /// `_as_ordered_terms`).
    pub fn set_terms_hook(&mut self, hook: TermsHook<'a>) {
        self.terms_hook = Some(hook);
    }

    /// `_print(e)`; with `skip_root`, the hook isn't consulted for `e`.
    pub fn print_at(&mut self, e: &Expr, skip_root: bool) -> String {
        self.skip_hook = skip_root;
        let s = self.repr(e);
        self.skip_hook = false;
        s
    }

    pub fn order(&self) -> PrintOrder {
        self.order
    }

    pub fn ordered_terms(&mut self, e: &Expr) -> Vec<Expr> {
        match self.terms_hook.as_mut() {
            Some(h) => h(e),
            None => terms_in_order(e, self.order),
        }
    }

    pub fn reprs(&mut self, args: &[Expr]) -> String {
        let parts: Vec<String> = args.iter().map(|a| self.repr(a)).collect();
        parts.join(", ")
    }

    /// `srepr(e)` (`ReprPrinter`).
    pub fn repr(&mut self, e: &Expr) -> String {
        crate::recursion::nested_n_or(crate::recursion::PRINT_WEIGHT, String::new, || {
            self.repr_guarded(e)
        })
    }

    fn repr_guarded(&mut self, e: &Expr) -> String {
        if !std::mem::take(&mut self.skip_hook)
            && let Some(s) = self.hook.as_mut().and_then(|h| h(e, 0))
        {
            return s;
        }
        self.repr_inner(e)
    }

    fn repr_inner(&mut self, e: &Expr) -> String {
        match e.node() {
            Node::Number(Number::Integer(i)) => format!("Integer({i})"),
            Node::Number(Number::Rational(r)) => format!("Rational({}, {})", r.numer(), r.denom()),
            Node::Number(Number::Float(f)) => float_repr(f),
            Node::Symbol(s) => {
                let mut attrs: Vec<String> = s
                    .given()
                    .iter()
                    .map(|(f, v)| format!("{}={}", f.name(), if *v { "True" } else { "False" }))
                    .chain(
                        s.custom_assumptions()
                            .iter()
                            .map(|(k, v)| format!("{k}={}", if *v { "True" } else { "False" })),
                    )
                    .collect();
                let class = match s.dummy_index() {
                    // The dummy index prints like an assumption, last.
                    Some(i) => {
                        attrs.push(format!("dummy_index={i}"));
                        "Dummy"
                    }
                    // ReprPrinter._print_WildFunction
                    None if s.is_wild_function() => return format!("WildFunction('{}')", s.name()),
                    None if s.is_wild() => "Wild",
                    // A user subclass of Symbol prints with its class name.
                    None => match s.subclass() {
                        Some(c) => {
                            if c.has(crate::opaque::hooks::REPR) {
                                if let Some(r) = c.def().repr(e) {
                                    return r;
                                }
                            }
                            c.name()
                        }
                        None => "Symbol",
                    },
                };
                // `repr(expr.name)`: a `str` subclass name shows its own repr.
                let name = match s.name_repr() {
                    Some(r) => r.to_string(),
                    None => py_str_repr(s.name()),
                };
                if attrs.is_empty() {
                    format!("{class}({name})")
                } else {
                    format!("{class}({name}, {})", attrs.join(", "))
                }
            }
            // ReprPrinter._print_Str
            Node::Str(s) => format!("Str({})", py_str_repr(s)),
            Node::Special(s) => match s {
                Special::ImaginaryUnit => "I".into(),
                Special::Pi => "pi".into(),
                Special::E => "E".into(),
                Special::Infinity => "oo".into(),
                Special::NegativeInfinity => "-oo".into(),
                Special::ComplexInfinity => "zoo".into(),
                Special::NaN => "nan".into(),
                Special::True => "true".into(),
                Special::False => "false".into(),
                s => s.name().into(),
            },
            Node::Add(_) => {
                let terms = match self.terms_hook.as_mut() {
                    Some(h) => h(e),
                    _ => terms_in_order(e, self.order),
                };
                format!("Add({})", self.reprs(&terms))
            }
            Node::Mul(_) if self.order.args_factors() => {
                format!("Mul({})", self.reprs(&sympy_args(e)))
            }
            Node::Mul(_) => {
                // as_ordered_factors: args_cnc splits a negative coefficient
                // into -1 and its magnitude.
                let c = e.context();
                let mut cpart = sympy_args(e);
                if let Some(n) = Coeff::of(&cpart[0]).filter(Coeff::is_number_class) {
                    if n.is_negative() && !n.is_minus_one() {
                        let m = n.neg().expr(&c);
                        cpart.splice(0..1, [c.int(-1), m]);
                    }
                }
                crate::order::sort_factors(&mut cpart);
                format!("Mul({})", self.reprs(&cpart))
            }
            Node::Pow([b, x]) => format!("Pow({}, {})", self.repr(b), self.repr(x)),
            Node::Func(f, _) => {
                format!("{}({})", crate::ext::func_name(*f), self.reprs(&pargs(e)))
            }
            Node::Compound(k, _) if k.is_singleton_set() => k.name().to_string(),
            // `Basic`'s repr: the arguments, not the domain.
            Node::Compound(k @ (Compound::Poly | Compound::PurePoly), _) => {
                format!("{}({})", k.name(), self.reprs(e.args()))
            }
            Node::Compound(k, _) if k.is_vector() => self.repr_vector(e, *k),
            // A predicate prints as `Q.<name>`, as in its str.
            Node::Compound(Compound::Predicate(p), _) => format!("Q.{}", p.name()),
            Node::Compound(Compound::UndefinedPredicate, a) => {
                format!("Q.{}", super::str::compound::str_name(&a[0]))
            }
            // An extension class's printer rules.
            Node::Compound(Compound::Ext(h), _)
                if let Some(s) =
                    crate::display::rules::family(h.family).and_then(|r| r.repr(self, e)) =>
            {
                s
            }
            Node::Compound(k, a) => {
                let name = crate::predicate::class_name(*k, a);
                format!("{name}({})", self.reprs(a))
            }
            Node::Opaque(..)
                if let Some(s) = crate::display::rules::opaque().find_map(|r| r.repr(self, e)) =>
            {
                s
            }
            Node::Opaque(c, _) => {
                let a = e.args();
                if c.has(crate::opaque::hooks::REPR) {
                    if let Some(s) = c.def().repr(e) {
                        return s;
                    }
                }
                // ReprPrinter reads a Predicate's name independently of any
                // custom string printer. A user _sympyrepr still wins above.
                if c.is_predicate() {
                    let name = c.def().predicate_name(e);
                    return format!("Q.{}", name.as_deref().unwrap_or_else(|| c.name()));
                }
                if c.kind().is_atomic_expr() {
                    return to_str(e);
                }
                // `_print_AlgebraicNumber`: the root and `coeffs()`, a list.
                if c.name() == "AlgebraicNumber" && a.len() >= 2 {
                    let coeffs = crate::ext::polys::polys()
                        .algebraic_coeffs(crate::expr::Context::global(), &a[0], a[1].args())
                        .unwrap_or_else(|| a[1].args().to_vec());
                    return format!(
                        "AlgebraicNumber({}, [{}])",
                        self.repr(&a[0]),
                        self.reprs(&coeffs)
                    );
                }
                format!("{}({})", c.name(), self.reprs(a))
            }
            Node::Apply(h, _) => {
                let args = self.reprs(&sympy_args(e));
                if h.is_undefined() {
                    // Function('f')(Symbol('x')); SymPy omits the assumptions.
                    format!("Function('{}')({args})", h.name())
                } else {
                    format!("{}({args})", h.name())
                }
            }
        }
    }
}
