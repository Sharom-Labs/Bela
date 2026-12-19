//! Structural linear decomposition and nonfinite guards used below proof algorithms.
use crate::assume::{Fact, ask};
use crate::expr::{Context, Expr, Node, Special};
use crate::order::sympy_args;

/// An explicit infinity times ordinary scalar atoms can be infinite or
/// undefined (a zero factor), but cannot equal a finite scalar. This is only a
/// simplification proof, not a new constructor rule or a global infinity fact.
pub fn infinite_scalar_product(e: &Expr) -> bool {
    let Node::Mul(args) = e.node() else {
        return false;
    };
    if args.len() > 16 {
        return false;
    }
    let mut infinite = false;
    for arg in args.iter() {
        match arg.node() {
            Node::Special(
                Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity,
            ) => infinite = true,
            Node::Number(_) if ask(arg, Fact::Finite) == Some(true) => {}
            Node::Symbol(s)
                if s.subclass().is_none()
                    && !s.is_wild()
                    && !s.is_wild_function()
                    && s.custom_assumptions().is_empty()
                    && ask(arg, Fact::Commutative) == Some(true) => {}
            _ => return false,
        }
    }
    infinite
}

/// Literal scalar infinities cannot be moved through field arithmetic.
/// AccumBounds endpoints are different: the interval has its own valid
/// overloaded arithmetic (for example, [-oo,oo] - a finite real is itself).
#[doc(hidden)]
pub fn has_nonfinite_scalar(e: &Expr) -> bool {
    let mut pending = vec![e.clone()];
    while let Some(e) = pending.pop() {
        if crate::calculus::accumbounds::is_accum(&e) {
            continue;
        }
        if matches!(
            e.node(),
            Node::Special(
                crate::Special::Infinity
                    | crate::Special::NegativeInfinity
                    | crate::Special::ComplexInfinity
                    | crate::Special::NaN
            )
        ) {
            return true;
        }
        pending.extend_from_slice(e.args());
    }
    false
}

impl Context {
    /// `_lin_eq2dict(a, symset)`:  the constant term and the coefficient of
    /// each symbol, in insertion order; `None` for a nonlinear term.
    pub fn lin_eq2dict(&self, a: &Expr, syms: &[Expr]) -> Option<(Expr, Vec<(Expr, Expr)>)> {
        if syms.contains(a) {
            return Some((self.zero(), vec![(a.clone(), self.one())]));
        }
        match a.node() {
            Node::Add(_) => self.lin_terms2dict(&sympy_args(a), syms),
            Node::Mul(_) => {
                let mut terms: Option<Vec<(Expr, Expr)>> = None;
                let mut terms_coeff = self.one();
                let mut coeff_list = vec![];
                for ai in sympy_args(a) {
                    let (ci, ti) = self.lin_eq2dict(&ai, syms)?;
                    if ti.is_empty() {
                        coeff_list.push(ci);
                    } else if terms.is_none() {
                        terms = Some(ti);
                        terms_coeff = ci;
                    } else {
                        return None;
                    }
                }
                let coeff = match coeff_list.len() {
                    0 => self.one(),
                    1 => coeff_list.pop().unwrap(),
                    _ => self.raw_mul(coeff_list),
                };
                match terms {
                    None => Some((coeff, vec![])),
                    Some(t) => {
                        let t = t
                            .into_iter()
                            .map(|(s, c)| (s, self.mul_(vec![coeff.clone(), c])))
                            .collect();
                        Some((self.mul_(vec![coeff, terms_coeff]), t))
                    }
                }
            }
            _ => {
                let free = self.free_symbols(a);
                if syms.iter().any(|s| free.contains(s)) {
                    None
                } else {
                    Some((a.clone(), vec![]))
                }
            }
        }
    }

    /// `_lin_eq2dict` of a sum given as its terms.
    pub fn lin_terms2dict(
        &self,
        args: &[Expr],
        syms: &[Expr],
    ) -> Option<(Expr, Vec<(Expr, Expr)>)> {
        let mut terms_list: Vec<(Expr, Vec<Expr>)> = vec![];
        let mut coeff_list = vec![];
        for ai in args {
            let (ci, ti) = self.lin_eq2dict(ai, syms)?;
            coeff_list.push(ci);
            for (m, c) in ti {
                match terms_list.iter_mut().find(|(k, _)| *k == m) {
                    Some(e) => e.1.push(c),
                    None => terms_list.push((m, vec![c])),
                }
            }
        }
        let terms = terms_list
            .into_iter()
            .map(|(s, cs)| (s, self.add_(cs)))
            .collect();
        Some((self.add_(coeff_list), terms))
    }

    /// `linear_coeffs(eq, *syms)`: the coefficients of `syms` and the
    /// constant term; `None` where SymPy raises `NonlinearError`.
    pub fn linear_coeffs(&self, eq: &Expr, syms: &[Expr]) -> Option<Vec<Expr>> {
        let (c, d) = self.lin_eq2dict(eq, syms)?;
        Some(self.linear_coeffs_vec(c, d, syms))
    }

    /// `linear_coeffs(Add(*terms, evaluate=False), x)`.
    pub fn linear_coeffs_terms(&self, terms: &[Expr], x: &Expr) -> Option<Vec<Expr>> {
        let (c, d) = self.lin_terms2dict(terms, std::slice::from_ref(x))?;
        Some(self.linear_coeffs_vec(c, d, std::slice::from_ref(x)))
    }

    pub fn linear_coeffs_vec(&self, c: Expr, d: Vec<(Expr, Expr)>, syms: &[Expr]) -> Vec<Expr> {
        let mut rv: Vec<Expr> = syms
            .iter()
            .map(|s| {
                d.iter()
                    .find(|(k, _)| k == s)
                    .map_or_else(|| self.zero(), |(_, v)| v.clone())
            })
            .collect();
        rv.push(c);
        rv
    }
}
