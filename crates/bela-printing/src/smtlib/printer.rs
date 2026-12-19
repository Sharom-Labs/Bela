//! `SMTLibPrinter`'s methods: `_print` dispatches a node to the method of
//! the first class of its MRO the printer has one for, after offering it
//! to the hook (a Python subclass's methods, a class's `_smtlib`).

use crate::assume::{Fact, ask};
use crate::display::settings::StrHook;
use crate::display::to_str;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;
use crate::predicate::{Pred, as_applied_builtin, as_predicate};

use super::{
    Key, SmtError, SmtResult, SmtlibSettings, SymbolTable, class_key, classes, is_legal_name,
    undefined_head,
};

/// The `_print_<Class>` methods of `SMTLibPrinter` for expressions.
pub const METHODS: &[&str] = &[
    "Function",
    "Relational",
    "BooleanFunction",
    "Expr",
    "Unequality",
    "Piecewise",
    "Interval",
    "AppliedPredicate",
    "AppliedBinaryRelation",
    "BooleanTrue",
    "BooleanFalse",
    "Float",
    "Rational",
    "Integer",
    "Symbol",
    "NumberSymbol",
    "Exp1",
];

/// Every `_print_<Class>` method of `SMTLibPrinter`, with those for
/// Python objects (`int`, `float` and function classes).
pub const PY_METHODS: &[&str] = &[
    "Function",
    "Relational",
    "BooleanFunction",
    "Expr",
    "Unequality",
    "Piecewise",
    "Interval",
    "AppliedPredicate",
    "AppliedBinaryRelation",
    "BooleanTrue",
    "BooleanFalse",
    "Float",
    "float",
    "Rational",
    "Integer",
    "int",
    "Symbol",
    "NumberSymbol",
    "UndefinedFunction",
    "Exp1",
];

/// An argument of `_s_expr`: a string as it is, or something to print.
pub enum Arg<'e> {
    Str(String),
    Expr(&'e Expr),
}

/// SymPy's `SMTLibPrinter`.
pub struct SmtlibPrinter<'a> {
    pub settings: SmtlibSettings,
    pub symbol_table: SymbolTable,
    hook: Option<StrHook<'a>>,
    /// Don't call the hook for the next node.
    skip_hook: bool,
    /// SymPy's `_print_level`.
    level: i64,
}

impl<'a> SmtlibPrinter<'a> {
    pub fn new(settings: SmtlibSettings, symbol_table: SymbolTable) -> SmtlibPrinter<'a> {
        SmtlibPrinter {
            settings,
            symbol_table,
            hook: None,
            skip_hook: false,
            level: 0,
        }
    }

    /// Print through `hook` first.
    pub fn set_hook(&mut self, hook: StrHook<'a>) {
        self.hook = Some(hook);
    }

    /// `__init__`'s checks: the type and constant names are legal.
    pub fn check_names(&self) -> SmtResult<()> {
        let types = self.settings.known_types.0.iter().map(|(_, v)| v);
        let constants = self.settings.known_constants.0.iter().map(|(_, v)| v);
        if types.chain(constants).all(|n| is_legal_name(n)) {
            Ok(())
        } else {
            Err(SmtError::AssertionError)
        }
    }

    /// `doprint(e)`.
    pub fn doprint(&mut self, e: &Expr) -> SmtResult<String> {
        self.print_at(e, 0, false, None)
    }

    /// `_print(e)` from a method running at `level`; with `skip_root`, the
    /// hook isn't consulted for `e` itself; with `method`, `e` is printed
    /// by `_print_<method>`.
    pub fn print_at(
        &mut self,
        e: &Expr,
        level: i64,
        skip_root: bool,
        method: Option<&str>,
    ) -> SmtResult<String> {
        self.level = level;
        self.skip_hook = skip_root;
        let r = match method {
            Some(m) => {
                self.skip_hook = false;
                self.level += 1;
                let r = self.method(m, e);
                self.level -= 1;
                r
            }
            None => self.print(e),
        };
        self.skip_hook = false;
        r
    }

    /// The SMT name of known function `k`, or `KeyError(k)`.
    pub fn known_function(&self, k: &Key) -> SmtResult<&str> {
        match self.settings.known_functions.get(k) {
            Some(op) => Ok(op),
            None => Err(SmtError::Key(k.clone())),
        }
    }

    /// `_s_expr(op, args)`.
    pub fn s_expr(&mut self, op: &str, args: &[Arg<'_>]) -> SmtResult<String> {
        let mut parts = Vec::with_capacity(args.len());
        for a in args {
            parts.push(match a {
                Arg::Str(s) => s.clone(),
                Arg::Expr(e) => self.print(e)?,
            });
        }
        Ok(format!("({op} {})", parts.join(" ")))
    }

    fn s_expr_of(&mut self, op: &str, args: &[Expr]) -> SmtResult<String> {
        let args: Vec<Arg<'_>> = args.iter().map(Arg::Expr).collect();
        self.s_expr(op, &args)
    }

    /// `_print(e)`.
    pub fn print(&mut self, e: &Expr) -> SmtResult<String> {
        crate::recursion::nested_n(crate::recursion::PRINT_WEIGHT, || self.print_guarded(e))
            .unwrap_or(Err(SmtError::RecursionError))
    }

    fn print_guarded(&mut self, e: &Expr) -> SmtResult<String> {
        self.level += 1;
        let r = self.dispatch(e);
        self.level -= 1;
        r
    }

    fn dispatch(&mut self, e: &Expr) -> SmtResult<String> {
        if !std::mem::take(&mut self.skip_hook)
            && let Some(h) = self.hook.as_mut()
            && let Some(s) = h(e, self.level.max(0) as u32)
        {
            return Ok(s);
        }
        for c in classes(e) {
            if METHODS.contains(&c) {
                return self.method(c, e);
            }
        }
        Err(SmtError::NotImplemented(e.clone()))
    }

    /// `_print_<name>(e)`.
    pub fn method(&mut self, name: &str, e: &Expr) -> SmtResult<String> {
        match name {
            "Function" | "Relational" | "BooleanFunction" | "Expr" => self.function(e),
            "Unequality" => self.unequality(e),
            "Piecewise" => {
                let pairs = sympy_args(e);
                self.piecewise(&pairs)
            }
            "Interval" => self.interval(e),
            "AppliedPredicate" => self.applied_predicate(e),
            "AppliedBinaryRelation" => self.applied_binary_relation(e),
            "BooleanTrue" => Ok("true".into()),
            "BooleanFalse" => Ok("false".into()),
            "Float" => match e.node() {
                Node::Number(Number::Float(f)) => self.float(f),
                _ => Err(SmtError::NotImplemented(e.clone())),
            },
            "Rational" => match e.node() {
                Node::Number(Number::Rational(r)) => Ok(format!("(/ {} {})", r.numer(), r.denom())),
                Node::Number(Number::Integer(i)) => Ok(format!("(/ {i} 1)")),
                _ => Err(SmtError::NotImplemented(e.clone())),
            },
            "Integer" => match e.node() {
                Node::Number(Number::Integer(i)) => Ok(i.to_string()),
                _ => Err(SmtError::AssertionError),
            },
            "Symbol" => match e.node() {
                Node::Symbol(s) if is_legal_name(s.name()) => Ok(s.name().to_string()),
                _ => Err(SmtError::AssertionError),
            },
            "NumberSymbol" => self.number_symbol(e),
            "Exp1" => self.exp1(e),
            _ => Err(SmtError::NotImplemented(e.clone())),
        }
    }

    /// `_print_Function(e)` (also `_print_Relational`, `_print_Expr`, ...).
    pub fn function(&mut self, e: &Expr) -> SmtResult<String> {
        let kf = &self.settings.known_functions;
        let op = if let Some(op) = kf.get(&Key::Expr(e.clone())) {
            op.clone()
        } else if let Some(op) = kf.get(&class_key(e)) {
            op.clone()
        } else if let Some(h) = undefined_head(e) {
            h.name().to_string()
        } else if let Some((f, arguments)) = binary_relation(e)
            && let Some(op) = kf.get(&Key::Expr(f.clone()))
        {
            let op = op.clone();
            let arguments = arguments.to_vec();
            return self.s_expr_of(&op, &arguments);
        } else {
            return Err(SmtError::Key(Key::Expr(e.clone())));
        };
        self.s_expr_of(&op, &sympy_args(e))
    }

    /// `_print_Unequality(e)`.
    pub fn unequality(&mut self, e: &Expr) -> SmtResult<String> {
        if self.settings.known_functions.contains(&class_key(e)) {
            return self.function(e);
        }
        let eq = self.known_function(&Key::named("Equality"))?.to_string();
        let not = self.known_function(&Key::named("Not"))?.to_string();
        let inner = self.s_expr_of(&eq, &sympy_args(e))?;
        self.s_expr(&not, &[Arg::Str(inner)])
    }

    /// `_print_Piecewise`'s recursion over the `(expr, cond)` pairs.
    fn piecewise(&mut self, pairs: &[Expr]) -> SmtResult<String> {
        let Some(first) = pairs.first() else {
            return Err(SmtError::AssertionError);
        };
        let pair = sympy_args(first);
        let (e, c) = (&pair[0], &pair[1]);
        if pairs.len() == 1 {
            if !matches!(c.node(), Node::Special(Special::True)) {
                return Err(SmtError::AssertionError);
            }
            return self.print(e);
        }
        let ite = self.known_function(&Key::named("ITE"))?.to_string();
        let rest = self.piecewise(&pairs[1..])?;
        self.s_expr(&ite, &[Arg::Expr(c), Arg::Expr(e), Arg::Str(rest)])
    }

    /// `_print_Interval(e)`.
    fn interval(&mut self, e: &Expr) -> SmtResult<String> {
        let ctx = e.context();
        let (start, end) = match e.args() {
            [s, t, ..] => (s.clone(), t.clone()),
            _ => (
                ctx.special(Special::NegativeInfinity),
                ctx.special(Special::Infinity),
            ),
        };
        let si = ask(&start, Fact::Infinite);
        let ei = ask(&end, Fact::Infinite);
        if si == Some(true) && ei == Some(true) {
            Ok(String::new())
        } else if si != ei {
            Err(SmtError::ValueError(format!(
                "One-sided intervals (`{}`) are not supported in SMT.",
                to_str(e)
            )))
        } else {
            Ok(format!("[{}, {}]", to_str(&start), to_str(&end)))
        }
    }

    /// `_print_AppliedPredicate(e)`: a sign predicate as the relation to 0.
    fn applied_predicate(&mut self, e: &Expr) -> SmtResult<String> {
        let rel = match as_applied_builtin(e) {
            Some((p, args)) if !args.is_empty() => {
                let rel = match p {
                    Pred::Positive => Pred::Gt,
                    Pred::Negative => Pred::Lt,
                    Pred::Zero => Pred::Eq,
                    Pred::NonPositive => Pred::Le,
                    Pred::NonNegative => Pred::Ge,
                    Pred::NonZero => Pred::Ne,
                    _ => return Err(not_handled(e)),
                };
                let ctx = e.context();
                Some(ctx.q(rel, &[args[0].clone(), ctx.integer(0)]))
            }
            _ => None,
        };
        match rel {
            Some(rel) => self.applied_binary_relation(&rel),
            None => Err(not_handled(e)),
        }
    }

    /// `_print_AppliedBinaryRelation(e)`.
    fn applied_binary_relation(&mut self, e: &Expr) -> SmtResult<String> {
        if let Some((Pred::Ne, args)) = as_applied_builtin(e)
            && let [a, b] = args
        {
            let ne = e
                .context()
                .relational(Compound::Unequality, a, b)
                .map_err(|_| SmtError::Host)?;
            return self.unequality(&ne);
        }
        self.function(e)
    }
}

/// `ValueError("Predicate (`e`) is not handled.")`.
fn not_handled(e: &Expr) -> SmtError {
    SmtError::ValueError(format!("Predicate (`{}`) is not handled.", to_str(e)))
}

/// An `AppliedBinaryRelation`'s function and arguments.
fn binary_relation(e: &Expr) -> Option<(&Expr, &[Expr])> {
    match e.node() {
        Node::Compound(Compound::AppliedPredicate, a) if !a.is_empty() => {
            let binary = match as_predicate(&a[0]) {
                Some(crate::predicate::PredRef::Builtin(p)) => p.is_binary(),
                _ => false,
            };
            binary.then(|| (&a[0], &a[1..]))
        }
        _ => None,
    }
}
