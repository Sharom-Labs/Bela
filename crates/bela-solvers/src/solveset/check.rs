//! `domain_check`, `_is_finite_with_finite_vars` and
//! `_is_function_class_equation`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::FuncClass;
use crate::assume::{Fact, facts};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::util::{has, is_hyp_func, is_trig_func};

/// `_is_function_class_equation(func_class, f, symbol)`.
pub fn is_function_class_equation(c: &Context, class: FuncClass, f: &Expr, symbol: &Expr) -> bool {
    match f.node() {
        Node::Mul(_) | Node::Add(_) => f
            .args()
            .iter()
            .all(|a| is_function_class_equation(c, class, a, symbol)),
        Node::Pow([b, e]) => {
            if !has(e, symbol) {
                is_function_class_equation(c, class, b, symbol)
            } else {
                false
            }
        }
        _ if !has(f, symbol) => true,
        Node::Func(g, a)
            if (class == FuncClass::Trig && is_trig_func(*g))
                || (class == FuncClass::Hyp && is_hyp_func(*g)) =>
        {
            match c.poly_new(&a[0], std::slice::from_ref(symbol), None) {
                Ok(p) => c.poly_degree(&p, 0).is_none_or(|d| d <= 1),
                Err(_) => false,
            }
        }
        _ => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetCheckContext {
    /// `domain_check(f, symbol, p)`: whether `f` stays finite at
    /// `symbol = p`.
    fn domain_check(&self, f: &Expr, symbol: &Expr, p: &Expr) -> Result<bool>;
    /// `_is_finite_with_finite_vars(f, domain)`.
    fn is_finite_with_finite_vars_pub(&self, f: &Expr, domain: &Expr) -> Result<Option<bool>>;
    /// `_term_factors(f)`.
    fn term_factors_pub(&self, f: &Expr) -> Vec<Expr>;
    /// `_invert_real(f, g_ys, symbol)`.
    fn invert_real_pub(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)>;
    /// `_invert_complex(f, g_ys, symbol)`.
    fn invert_complex_pub(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)>;
}

impl SolvesetCheckContext for crate::Context {
    fn domain_check(&self, f: &Expr, symbol: &Expr, p: &Expr) -> Result<bool> {
        if facts(p).infinite() == Some(true) {
            return Ok(false);
        }
        self.domain_check_(f, symbol, p)
    }
    fn is_finite_with_finite_vars_pub(&self, f: &Expr, domain: &Expr) -> Result<Option<bool>> {
        self.check_all([f, domain])?;
        self.is_finite_with_finite_vars(f, domain)
    }
    fn term_factors_pub(&self, f: &Expr) -> Vec<Expr> {
        crate::util::term_factors(self, f)
    }
    fn invert_real_pub(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)> {
        self.check_all([f, g_ys, symbol])?;
        self.invert_real_(f, g_ys, symbol)
    }
    fn invert_complex_pub(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)> {
        self.check_all([f, g_ys, symbol])?;
        self.invert_complex_(f, g_ys, symbol)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetCheckContextInternal {
    fn domain_check_(&self, f: &Expr, symbol: &Expr, p: &Expr) -> Result<bool>;
    /// `_is_finite_with_finite_vars(f, domain)`.
    fn is_finite_with_finite_vars(&self, f: &Expr, domain: &Expr) -> Result<Option<bool>>;
}

impl SolvesetCheckContextInternal for crate::Context {
    fn domain_check_(&self, f: &Expr, symbol: &Expr, p: &Expr) -> Result<bool> {
        if f.args().is_empty() && facts(f).finite() == Some(true) {
            return Ok(true);
        }
        if facts(&self.subs(f, symbol, p)?).infinite() == Some(true) {
            return Ok(false);
        }
        if let Node::Func(Func::Piecewise, pairs) = f.node() {
            for pair in pairs.iter() {
                let (expr, cond) = (&pair.args()[0], &pair.args()[1]);
                let cs = self.subs(cond, symbol, p)?;
                if crate::set_node::is_false(&cs) {
                    continue;
                }
                if crate::set_node::is_true(&cs) {
                    return self.domain_check_(expr, symbol, p);
                }
                return Ok(true);
            }
            return Ok(true);
        }
        for g in crate::order::sympy_args(f) {
            if !self.domain_check_(&g, symbol, p)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn is_finite_with_finite_vars(&self, f: &Expr, domain: &Expr) -> Result<Option<bool>> {
        let real = self.is_real_domain(domain)?;
        let mut map = ExprMap::default();
        for s in self.free_symbols(f) {
            let Node::Symbol(sym) = s.node() else {
                continue;
            };
            let mut a: Vec<(Fact, bool)> = sym.assumptions().to_vec();
            if !a.iter().any(|(k, _)| *k == Fact::Finite) {
                a.push((Fact::Finite, true));
            }
            let extra = if real { Fact::Real } else { Fact::Complex };
            if !a.iter().any(|(k, _)| *k == extra) {
                a.push((extra, true));
            }
            map.insert(s.clone(), self.dummy(None, &a, None)?);
        }
        Ok(facts(&self.xreplace_one(f, &map)).finite())
    }
}
