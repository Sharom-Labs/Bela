//! Functions (`_print_Function` and the per-function printers).
//!
//! SymPy picks a function's printer by class: the first class in its MRO
//! with a `_print_<Class>` method, and `_print_Function` passes on to
//! `_print_<name>` by the function's name. Either way the name decides,
//! so a function prints here by its name ([`special`]), else in the
//! generic form: its name as a LaTeX command, a letter or an operator
//! name, then the arguments in brackets. An undefined function always
//! prints in the generic form.

mod special;

use crate::expr::{Expr, Func, Node};
use crate::order::sympy_args;

use super::LatexPrinter;
use super::kinds::needs_function_brackets;
use super::settings::InvTrig;
use super::symbols::{function_name, is_accepted_function};

/// The inverse trigonometric and hyperbolic functions, whose names follow
/// the `inv_trig_style` setting.
const INV_TRIG: &[&str] = &[
    "asin", "acos", "atan", "acsc", "asec", "acot", "asinh", "acosh", "atanh", "acsch", "asech",
    "acoth",
];

/// The name of the printer method a function's class dispatches to:
/// `exp` prints as `ExpBase`.
fn method_name(name: &str) -> &str {
    match name {
        "exp" | "exp_polar" => "ExpBase",
        _ => name,
    }
}

impl LatexPrinter<'_> {
    /// `_print(f(...), exp=exp)` for a function application.
    pub(super) fn print_function(&mut self, e: &Expr, exp: Option<&str>) -> String {
        let (name, undefined) = match e.node() {
            Node::Func(f, _) => (f.name().to_string(), false),
            Node::Apply(h, _) => (h.name().to_string(), h.is_undefined()),
            _ => unreachable!("not a function"),
        };
        if !undefined {
            if let Node::Func(Func::Piecewise, a) = e.node() {
                return self.print_piecewise(a);
            }
            if let Some(s) = self.special_function(method_name(&name), e, exp) {
                return s;
            }
        }
        self.generic_function(&name, &sympy_args(e), exp)
    }

    /// The generic branch of `_print_Function`.
    pub(super) fn generic_function(
        &mut self,
        func: &str,
        args: &[Expr],
        exp: Option<&str>,
    ) -> String {
        let texargs: Vec<String> = args.iter().map(|a| self.print(a)).collect();
        let mut can_fold =
            self.s.fold_func_brackets && args.len() == 1 && !needs_function_brackets(&args[0]);
        let mut func = func.to_string();
        let mut power_case = false;
        if INV_TRIG.contains(&func.as_str()) {
            match self.s.inv_trig_style {
                InvTrig::Abbreviated => {}
                InvTrig::Full => {
                    let pre = if func.ends_with('h') { "ar" } else { "arc" };
                    func = format!("{pre}{}", &func[1..]);
                }
                InvTrig::Power => {
                    func = func[1..].to_string();
                    power_case = true;
                    if exp.is_some() {
                        can_fold = false;
                    }
                }
            }
        }
        let split = self.s.disable_split_super_sub;
        let mut name = if power_case {
            if is_accepted_function(&func) {
                format!("\\{func}^{{-1}}")
            } else {
                format!("\\operatorname{{{func}}}^{{-1}}")
            }
        } else if let Some(exp) = exp {
            let f = self.parenthesize_super(&function_name(&func, split));
            format!("{f}^{{{exp}}}")
        } else {
            function_name(&func, split)
        };
        let joined = texargs.join(",");
        if can_fold {
            if is_accepted_function(&func) {
                name += &format!(" {{{joined}}}");
            } else {
                name += &joined;
            }
        } else {
            name += &format!("{{\\left({joined} \\right)}}");
        }
        if power_case && let Some(exp) = exp {
            name += &format!("^{{{exp}}}");
        }
        name
    }

    /// `_do_exponent(tex, exp)`: `\left(tex\right)^{exp}`.
    pub(super) fn do_exponent(tex: String, exp: Option<&str>) -> String {
        match exp {
            Some(e) => format!("\\left({tex}\\right)^{{{e}}}"),
            None => tex,
        }
    }

    /// `tex^{exp}`, or `tex` without an exponent.
    pub(super) fn with_exp(tex: String, exp: Option<&str>) -> String {
        match exp {
            Some(e) => format!("{tex}^{{{e}}}"),
            None => tex,
        }
    }
}
