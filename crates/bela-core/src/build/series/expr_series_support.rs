//! Shared expression operations used by asymptotic algorithms and kernel callers.

use super::expand::Hints;
use super::power_options::Combine;
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args;
use crate::per_node::PerNode;
use crate::traverse::post_order;

/// The Python exception class an [`Error`] stands for, for SymPy's
/// `except` clauses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exc {
    Value,
    NotImpl,
    Pole,
    Type,
    ZeroDiv,
    Other,
}

/// Drain both representations of a reconstruction error before a caller
/// catches it. Some function evaluators record the same error in both slots.
pub fn evaluation_result<T>(result: Result<T>) -> Result<T> {
    let pending = super::take_algorithm_error();
    result.and_then(|value| match pending {
        Some(error) => Err(error),
        None => Ok(value),
    })
}

pub fn exc(e: &Error) -> Exc {
    match e {
        // RecursionError is not caught by the series code's handlers.
        Error::Unsupported(m) if m.starts_with(RECURSION_MSG) => Exc::Other,
        Error::InvalidArgument(_) | Error::Unpack { .. } => Exc::Value,
        Error::Unsupported(_) | Error::NotImplemented(_) => Exc::NotImpl,
        Error::Pole(_) => Exc::Pole,
        Error::Type(_)
        | Error::RelationalTruth(_)
        | Error::Arity { .. }
        | Error::FunctionArity { .. } => Exc::Type,
        Error::ZeroDenominator | Error::ZeroDivision(_) => Exc::ZeroDiv,
        _ => Exc::Other,
    }
}

pub use crate::recursion::RECURSION_MSG;

pub fn pole(msg: impl Into<String>) -> Error {
    Error::Pole(msg.into())
}

pub fn not_impl(msg: impl Into<String>) -> Error {
    // An upstream NotImplementedError, not an engine feature-gap message.
    Error::NotImplemented(msg.into())
}

pub fn value_err(msg: impl Into<String>) -> Error {
    Error::InvalidArgument(msg.into())
}

pub fn type_err(msg: impl Into<String>) -> Error {
    Error::Type(msg.into())
}

pub fn is_order(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Order, _))
}

pub fn is_limit(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Limit, _))
}

pub fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_))
}

pub fn is_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_))
}

/// SymPy's `is_Pow` (which `exp(x)` is too, being `E**x` there).
pub fn is_pow(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_) | Node::Func(Func::Exp, _))
}

pub fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

pub fn is_func(e: &Expr, f: Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

/// `isinstance(e, Function)`: an applied built-in or user function
/// (`Min`/`Max` are not `Function`s in SymPy).
pub fn is_function(e: &Expr) -> bool {
    match e.node() {
        Node::Func(Func::Min | Func::Max, _) => false,
        Node::Func(..) | Node::Apply(..) => true,
        _ => false,
    }
}

pub fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(x) if *x == s)
}

pub fn is_nan(e: &Expr) -> bool {
    is_special(e, Special::NaN)
}

/// SymPy's `is_Number` (numbers and `oo`, `-oo`, `nan`).
pub use crate::build::expr_support::is_number_class;

/// SymPy's `is_Rational`.
pub fn is_rational(e: &Expr) -> bool {
    matches!(e.as_number(), Some(n) if n.is_exact())
}

/// SymPy's `is_Integer`.
pub fn is_integer_lit(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

pub fn is_float(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Float(_)))
}

/// `bool(e)` in Python: false for a zero number (and `false`).
pub fn truthy(e: &Expr) -> bool {
    super::matching::truthy(e)
}

/// `e.has(p)` for an expression `p` (any subexpression is `p`).
pub fn has(e: &Expr, p: &Expr) -> bool {
    super::matching::has_subexpr(e, p)
}

/// `e.has(f)` for a function class.
pub fn has_func(e: &Expr, f: Func) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        is_func(n, f)
            || (f == Func::Exp
                && matches!(n.node(), Node::Pow([b, _]) if is_special(b, Special::E)))
    })
}

/// `e.has(Order)`.
pub fn has_order(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_order)
}

/// `e.has(Symbol)`.
pub fn has_symbol(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_symbol)
}

/// Whether substituting `e` could make a function of an infinity: `e` is
/// a number or special value (the point of `subs(x, 0)` and the like).
/// `e.has(oo, -oo, zoo, nan)` (SymPy's `_illegal`).
pub fn has_illegal(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        matches!(
            n.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
                    | Special::NaN
            )
        )
    })
}

/// `e.has(s)` for a special value.
pub fn has_special(e: &Expr, s: Special) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| is_special(n, s))
}

/// `e.has(Float)`.
pub fn has_float(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_float)
}

/// `e.has(Piecewise)`.
pub fn has_piecewise(e: &Expr) -> bool {
    has_func_class(e, &|f| f == Func::Piecewise)
}

pub fn has_func_class(e: &Expr, pred: &dyn Fn(Func) -> bool) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if pred(*f)))
}

/// `e.atoms(Symbol)`, sorted by `default_sort_key`.
pub fn atoms_symbols(e: &Expr) -> Vec<Expr> {
    let mut v: Vec<Expr> = post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(is_symbol)
        .collect();
    let mut keys = crate::order::SortKeys;
    v.sort_by_cached_key(|s| keys.key(s));
    v
}

impl Context {
    /// `x in e.free_symbols`.
    pub fn has_free(&self, e: &Expr, x: &Expr) -> bool {
        if !has(e, x) {
            return false;
        }
        self.free_symbols(e).contains(x)
    }

    /// `e.free_symbols`, sorted by `default_sort_key`.
    pub fn free_symbols_sorted(&self, e: &Expr) -> Vec<Expr> {
        let mut v: Vec<Expr> = self.free_symbols(e).into_iter().collect();
        let mut keys = crate::order::SortKeys;
        v.sort_by_cached_key(|s| keys.key(s));
        v
    }

    /// `Add(*args)`, raising an error deferred while evaluating it (from
    /// the `contains` of an Order term).
    pub fn add_r(&self, args: Vec<Expr>) -> Result<Expr> {
        let r = self.add_(args);
        match super::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `Mul(*args)`, raising a deferred error.
    pub fn mul_r(&self, args: Vec<Expr>) -> Result<Expr> {
        let r = self.mul_(args);
        match super::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `Pow(b, e)`, raising a deferred error.
    pub fn pow_r(&self, b: &Expr, e: &Expr) -> Result<Expr> {
        let r = self.pow_(b, e);
        match super::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    pub fn sub_r(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let nb = self.neg_(b);
        self.add_r(vec![a.clone(), nb])
    }

    pub fn div_r(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let r = self.div_(a, b);
        match super::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `f(*args)` for a built-in function, raising an error from its
    /// `eval`.
    pub fn func_r(&self, f: Func, args: Vec<Expr>) -> Result<Expr> {
        let _ = super::func::take_eval_error();
        let r = self.func_(f, args);
        evaluation_result(Ok(r))
    }

    pub fn exp_(&self, e: &Expr) -> Result<Expr> {
        self.func_r(Func::Exp, vec![e.clone()])
    }

    pub fn log_(&self, e: &Expr) -> Result<Expr> {
        self.func_r(Func::Log, vec![e.clone()])
    }

    /// `e.subs(old, new)`.
    pub fn subs1(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        evaluation_result(self.subs_(e, old, new))
    }

    /// `e.subs(dict)` (an unordered collection of pairs).
    pub fn subs_map(&self, e: &Expr, d: &[(Expr, Expr)]) -> Result<Expr> {
        evaluation_result(self.subs_dict(e, d))
    }

    /// `e.xreplace({old: new})`.
    pub fn series_xreplace1(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        let map: crate::hash::ExprMap<Expr> = [(old.clone(), new.clone())].into_iter().collect();
        let r = self.xreplace_one(e, &map);
        match super::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `e.as_independent(*deps, as_Add=as_add)`.
    pub fn as_independent(&self, e: &Expr, deps: &[Expr], as_add: Option<bool>) -> (Expr, Expr) {
        if e.is_zero() {
            return (e.clone(), e.clone());
        }
        let want_add = as_add.unwrap_or(is_add(e));
        let (sym, other): (Vec<&Expr>, Vec<&Expr>) = deps.iter().partition(|d| is_symbol(d));
        let has_dep = |t: &Expr| -> bool {
            if other.iter().any(|o| has(t, o)) {
                return true;
            }
            if sym.is_empty() {
                return false;
            }
            let fs = self.free_symbols(t);
            sym.iter().any(|s| fs.contains(*s))
        };
        let (identity_is_add, func_matches) =
            (want_add, if want_add { is_add(e) } else { is_mul(e) });
        if !func_matches {
            let id = if identity_is_add {
                self.zero()
            } else {
                self.one()
            };
            return if has_dep(e) {
                (id, e.clone())
            } else {
                (e.clone(), id)
            };
        }
        let (args, nc) = if want_add {
            (sympy_args(e), Vec::new())
        } else {
            self.args_cnc_split(e)
        };
        let (mut depend, mut indep): (Vec<Expr>, Vec<Expr>) =
            args.into_iter().partition(|a| has_dep(a));
        if want_add {
            (self.add_(indep), self.unevaluated_add(depend))
        } else {
            // Independent noncommuting factors cannot move across a
            // dependent one. Extract only the initial independent prefix.
            for (i, factor) in nc.iter().enumerate() {
                if has_dep(factor) {
                    depend.extend_from_slice(&nc[i..]);
                    break;
                }
                indep.push(factor.clone());
            }
            (self.mul_(indep), self.unevaluated_mul(depend))
        }
    }

    /// `expand_mul(e)`.
    pub fn expand_mul_(&self, e: &Expr) -> Expr {
        self.expand_mul_deep(e)
    }

    /// `expand_power_base(e)`.
    pub fn expand_power_base_(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &Hints {
                deep: true,
                power_base: true,
                power_exp: false,
                mul: false,
                log: false,
                multinomial: false,
                basic: false,
                complex: false,
                force: false,
                trig: false,
                factor: false,
            },
        )
    }

    /// `expand_log(e)`.
    pub fn expand_log_(&self, e: &Expr) -> Expr {
        self.expand_log_only(e)
    }

    /// `_mexpand(e)`.
    pub fn mexp(&self, e: &Expr) -> Expr {
        self.expand_mul_deep(&self.expand_multinomial(e))
    }

    /// `powsimp(e, deep=True, combine='exp')`.
    pub fn powsimp_e(&self, e: &Expr) -> Expr {
        self.powsimp(e, true, Combine::Exp, false)
    }

    /// `e.cancel()`.
    pub fn cancel_(&self, e: &Expr) -> Result<Expr> {
        self.cancel(e, &[])
    }

    /// `e.trigsimp()`.
    pub fn trigsimp_series(&self, e: &Expr) -> Result<Expr> {
        let r = self.trigsimp(e, "matching", false)?;
        match super::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `ceiling(e)`.
    pub fn ceiling_(&self, e: &Expr) -> Result<Expr> {
        self.func_r(Func::Ceiling, vec![e.clone()])
    }

    /// `bool(a < b)`: a `TypeError` when the relation can't be decided.
    pub fn py_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.is_lt(a, b)
            .ok_or_else(|| type_err("cannot determine truth value of Relational"))
    }

    pub fn py_gt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.py_lt(b, a)
    }

    pub fn py_le(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.is_le(a, b)
            .ok_or_else(|| type_err("cannot determine truth value of Relational"))
    }

    pub fn py_ge(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.py_le(b, a)
    }

    /// A fresh `Dummy(name, **assumptions)`.
    pub fn new_dummy(&self, name: Option<&str>, given: &[(crate::assume::Fact, bool)]) -> Expr {
        self.dummy(name, given, None)
            .expect("consistent assumptions")
    }

    /// `Integer(v)`.
    pub fn int_(&self, v: i64) -> Expr {
        self.integer(Integer::from(v))
    }
}

pub fn positive(e: &Expr) -> Option<bool> {
    facts(e).positive()
}

pub fn negative(e: &Expr) -> Option<bool> {
    facts(e).negative()
}

pub fn zero(e: &Expr) -> Option<bool> {
    facts(e).zero()
}

pub fn infinite(e: &Expr) -> Option<bool> {
    facts(e).infinite()
}

pub fn finite(e: &Expr) -> Option<bool> {
    facts(e).finite()
}

impl Context {
    pub fn as_coeff_mul_deps(&self, e: &Expr, x: &Expr) -> (Expr, Vec<Expr>) {
        if is_mul(e) {
            let (dep, ind): (Vec<Expr>, Vec<Expr>) =
                sympy_args(e).into_iter().partition(|a| has(a, x));
            return (self.raw_mul(ind), dep);
        }
        if !has(e, x) {
            return (e.clone(), vec![]);
        }
        (self.one(), vec![e.clone()])
    }

    pub fn neg_r(&self, e: &Expr) -> Result<Expr> {
        let r = self.neg_(e);
        match crate::build::take_deferred_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    pub fn sqrt_r(&self, e: &Expr) -> Result<Expr> {
        self.pow_r(e, &self.rat(Integer::ONE, Integer::Small(2)))
    }

    pub fn limit_node(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        let i_oo = self.mul_(vec![self.imaginary_unit(), self.oo()]);
        let i_noo = self.mul_(vec![self.imaginary_unit(), self.neg_oo()]);
        let dir = if *z0 == self.oo() || *z0 == i_oo {
            "-"
        } else if *z0 == self.neg_oo() || *z0 == i_noo {
            "+"
        } else {
            dir
        };
        if has(z0, z) {
            return Err(not_impl(format!(
                "Limits approaching a variable point are not supported ({z} -> {z0})"
            )));
        }
        if !["+", "-", "+-"].contains(&dir) {
            return Err(value_err(format!(
                "direction must be one of '+', '-' or '+-', not {dir}"
            )));
        }
        let d = self.symbol(dir);
        Ok(self.intern(Node::Compound(
            Compound::Limit,
            vec![e.clone(), z.clone(), z0.clone(), d].into(),
        )))
    }

    pub fn rebuild_r(&self, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
        let _ = super::func::take_eval_error();
        evaluation_result(self.rebuild(e.node(), args))
    }

    pub fn uniquely_named_symbol_pub(&self, name: &str, e: &Expr) -> Expr {
        self.uniquely_named_symbol(name, e)
    }

    pub fn uniquely_named_symbol(&self, name: &str, e: &Expr) -> Expr {
        let mut names: Vec<String> = vec![];
        for n in post_order(std::slice::from_ref(e)) {
            match n.node() {
                Node::Symbol(s) => names.push(s.name().to_string()),
                Node::Apply(h, _) if h.is_undefined() => names.push(h.name().to_string()),
                _ => {}
            }
        }
        let mut x = name.to_string();
        while names.contains(&x) {
            let digits = x.chars().rev().take_while(|c| c.is_ascii_digit()).count();
            let (head, tail) = x.split_at(x.len() - digits);
            let k: i64 = if tail.is_empty() {
                0
            } else {
                tail.parse::<i64>().unwrap_or(0) + 1
            };
            x = format!("{head}{k}");
        }
        self.symbol(&x)
    }

    pub fn as_base_exp_strict(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            Node::Pow([b, x]) => (b.clone(), x.clone()),
            Node::Func(Func::Exp, a) => (self.special(Special::E), a[0].clone()),
            _ => (e.clone(), self.one()),
        }
    }

    pub fn remove_o(&self, e: &Expr) -> Expr {
        match e.node() {
            Node::Compound(Compound::Order, _) => self.zero(),
            Node::Add(_) => {
                let args: Vec<Expr> = sympy_args(e).into_iter().filter(|a| !is_order(a)).collect();
                self.raw_add(args)
            }
            _ => e.clone(),
        }
    }

    pub fn get_o(&self, e: &Expr) -> Option<Expr> {
        match e.node() {
            Node::Compound(Compound::Order, _) => Some(e.clone()),
            Node::Add(_) => {
                let args: Vec<Expr> = sympy_args(e).into_iter().filter(is_order).collect();
                if args.is_empty() {
                    None
                } else {
                    Some(self.raw_add(args))
                }
            }
            _ => None,
        }
    }

    pub fn coeff_mul_of(&self, e: &Expr, x: &Expr) -> (Expr, Expr) {
        let factors = match e.node() {
            Node::Mul(_) => sympy_args(e),
            _ => vec![e.clone()],
        };
        let (dep, indep): (Vec<Expr>, Vec<Expr>) = factors
            .into_iter()
            .partition(|f| post_order(std::slice::from_ref(f)).contains(x));
        (self.mul_(indep), self.mul_(dep))
    }

    pub fn is_polynomial(&self, e: &Expr, x: &Expr) -> bool {
        self.has_polynomial_parts(e, x, &mut PerNode::default())
    }

    fn has_polynomial_parts(&self, e: &Expr, x: &Expr, known: &mut PerNode<()>) -> bool {
        if !e.args().is_empty() && known.get(e).is_some() {
            return true;
        }
        let holds = match e.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => true,
            Node::Add(_) | Node::Mul(_) => sympy_args(e)
                .iter()
                .all(|a| self.has_polynomial_parts(a, x, known)),
            Node::Pow([b, ex]) => {
                if has(ex, x) {
                    false
                } else if has(b, x) {
                    self.has_polynomial_parts(b, x, known)
                        && is_integer_lit(ex)
                        && !ex.as_number().is_some_and(|n| n.is_negative())
                } else {
                    true
                }
            }
            Node::Func(Func::Exp, a) => !has(&a[0], x),
            _ => e == x || !self.has_free(e, x),
        };
        // The first one that isn't ends the walk.
        if holds {
            known.keep(e, &());
        }
        holds
    }
}

/// An Order's `(variable, point)` pairs.
pub type VarPoints = Vec<(Expr, Expr)>;

/// `o.expr`.
pub fn order_expr(o: &Expr) -> Result<&Expr> {
    o.args().first().ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute 'expr'",
            crate::order::class_name(o)
        ))
    })
}

/// `o.args[1:]` as `(variable, point)` pairs.
pub fn order_vp(o: &Expr) -> VarPoints {
    o.args()[1..]
        .iter()
        .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
        .collect()
}

pub fn order_variables(o: &Expr) -> Vec<Expr> {
    o.args()[1..].iter().map(|t| t.args()[0].clone()).collect()
}

pub fn order_point(o: &Expr) -> Vec<Expr> {
    o.args()[1..].iter().map(|t| t.args()[1].clone()).collect()
}
