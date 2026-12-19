//! Small expression helpers shared by the rules of `manualintegrate`.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::assume::{Fact, ask};
pub(crate) use crate::build::matching::mget;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special, WildProperty};
use crate::number::Number;

/// `isinstance(e, cls)` for a function class.
pub(crate) fn is_func(e: &Expr, f: Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

/// The function class of `e`, if it is a function application.
pub(crate) fn func_of(e: &Expr) -> Option<Func> {
    match e.node() {
        Node::Func(f, _) => Some(*f),
        _ => None,
    }
}

/// `isinstance(e, TrigonometricFunction)`.
pub(crate) fn is_trig(e: &Expr) -> bool {
    matches!(
        func_of(e),
        Some(Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc)
    )
}

/// `isinstance(e, HyperbolicFunction)`.
pub(crate) fn is_hyperbolic(e: &Expr) -> bool {
    matches!(
        func_of(e),
        Some(Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch)
    )
}

/// `isinstance(e, inverse_trig_functions)`: `atan, asin, acos, acot, acsc,
/// asec`.
pub(crate) fn is_inverse_trig(e: &Expr) -> bool {
    matches!(
        func_of(e),
        Some(Func::Atan | Func::Asin | Func::Acos | Func::Acot | Func::Acsc | Func::Asec)
    )
}

/// `isinstance(e, OrthogonalPolynomial)`.
pub(crate) fn is_orthogonal_poly(e: &Expr) -> bool {
    matches!(
        func_of(e),
        Some(
            Func::Jacobi
                | Func::Gegenbauer
                | Func::ChebyshevT
                | Func::ChebyshevU
                | Func::Legendre
                | Func::AssocLegendre
                | Func::Hermite
                | Func::HermiteProb
                | Func::Laguerre
                | Func::AssocLaguerre
        )
    )
}

pub(crate) fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

pub(crate) fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

/// `e.is_Integer`.
pub(crate) fn is_integer_atom(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

/// The Wild property `isinstance(n, Integer)` (also `n.is_Integer`).
#[derive(Debug)]
pub(crate) struct IsInteger;

impl WildProperty for IsInteger {
    fn id(&self) -> u64 {
        0x6d61_6e75_0000_0001
    }

    fn test(&self, e: &Expr) -> bool {
        is_integer_atom(e)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The Wild property `n.is_Integer and n.is_odd`.
#[derive(Debug)]
pub(crate) struct IsOddInteger;

impl WildProperty for IsOddInteger {
    fn id(&self) -> u64 {
        0x6d61_6e75_0000_0002
    }

    fn test(&self, e: &Expr) -> bool {
        is_integer_atom(e) && ask(e, Fact::Odd) == Some(true)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The Wild property `not x.is_zero`.
#[derive(Debug)]
pub(crate) struct NotZero;

impl WildProperty for NotZero {
    fn id(&self) -> u64 {
        0x6d61_6e75_0000_0003
    }

    fn test(&self, e: &Expr) -> bool {
        ask(e, Fact::Zero) != Some(true)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The Wild property `not (x.is_nonnegative and x.is_integer)`.
#[derive(Debug)]
pub(crate) struct NotNonnegInteger;

impl WildProperty for NotNonnegInteger {
    fn id(&self) -> u64 {
        0x6d61_6e75_0000_0004
    }

    fn test(&self, e: &Expr) -> bool {
        // `a and b` is falsy unless both are True.
        !(ask(e, Fact::Nonnegative) == Some(true) && ask(e, Fact::Integer) == Some(true))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The nodes of `e` in preorder, with repeats (`preorder_traversal`).
pub(crate) fn preorder(e: &Expr) -> Vec<Expr> {
    let mut out = vec![];
    let mut stack = vec![e.clone()];
    while let Some(n) = stack.pop() {
        stack.extend(crate::order::sympy_args(&n).into_iter().rev());
        out.push(n);
    }
    out
}

/// `e.find(pred)`: the distinct nodes satisfying `pred`, in preorder.
pub(crate) fn find(e: &Expr, pred: impl Fn(&Expr) -> bool) -> Vec<Expr> {
    let mut out: Vec<Expr> = vec![];
    for n in preorder(e) {
        if pred(&n) && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// `e.args` in SymPy's order.
pub(crate) fn args(e: &Expr) -> Vec<Expr> {
    crate::order::sympy_args(e)
}

/// The value of an `Integer`.
pub(crate) fn int_value(e: &Expr) -> Option<crate::number::Integer> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i.clone()),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualUtilContextInternal {
    /// `Wild(name, exclude=exclude, properties=[prop])`.
    fn mwild_p(&self, name: &str, exclude: &[Expr], prop: Arc<dyn WildProperty>) -> Result<Expr>;
    /// `x in e.free_symbols`.
    /// `x in e.free_symbols`.
    fn mfs(&self, e: &Expr, x: &Expr) -> bool;
    /// `e.has_free(x)`.
    fn mfree(&self, e: &Expr, x: &Expr) -> bool;
    /// `f(arg)`, evaluated.
    fn mf(&self, f: Func, arg: &Expr) -> Expr;
    /// `Heaviside(arg)`.
    fn mheaviside(&self, arg: &Expr) -> Expr;
    /// `sqrt(e)`.
    fn msqrt(&self, e: &Expr) -> Expr;
    fn mhalf(&self) -> Expr;
    /// `Ne(a, b)`.
    fn mne(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `Eq(a, b)`.
    fn meq(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a < b`.
    fn mlt(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a > b`.
    fn mgt(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `And(*args)`.
    fn mand(&self, args: Vec<Expr>) -> Result<Expr>;
    fn strue(&self) -> Expr;
    /// `simplify(e)`.
    fn msimplify(&self, e: &Expr) -> Result<Expr>;
    /// `e.diff(x)`.
    fn mdiff(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `e.cancel()`.
    fn mcancel(&self, e: &Expr) -> Result<Expr>;
    /// `e.subs(old, new)`.
    fn msubs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr>;
    /// `e.subs([(old, new), ...])`: in order.
    fn msubs_seq(&self, e: &Expr, seq: &[(Expr, Expr)]) -> Result<Expr>;
    /// `e.xreplace({old: new})`.
    fn mxreplace(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
    /// `e.is_rational_function(*syms)`.
    fn mis_ratfn(&self, e: &Expr, syms: &[Expr]) -> bool;
    /// `e.is_polynomial(*syms)`.
    fn mis_poly(&self, e: &Expr, syms: &[Expr]) -> bool;
    /// `e.is_algebraic_expr(*syms)`.
    fn mis_alg(&self, e: &Expr, syms: &[Expr]) -> bool;
    /// `Integral(f, x)`.
    fn mintegral(&self, f: &Expr, x: &Expr) -> Result<Expr>;
    /// `Piecewise(*pairs)`.
    fn mpiecewise(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr>;
}

impl ManualUtilContextInternal for crate::Context {
    fn mwild_p(&self, name: &str, exclude: &[Expr], prop: Arc<dyn WildProperty>) -> Result<Expr> {
        self.wild(name, &[], exclude.to_vec(), vec![prop])
    }
    fn mfs(&self, e: &Expr, x: &Expr) -> bool {
        self.free_symbols(e).contains(x)
    }
    fn mfree(&self, e: &Expr, x: &Expr) -> bool {
        match x.node() {
            Node::Symbol(_) => self.has_free_expr(e, x),
            // `e.has_free(f(t))`: a free subexpression
            _ => super::super::has(e, x),
        }
    }
    fn mf(&self, f: Func, arg: &Expr) -> Expr {
        self.func_(f, vec![arg.clone()])
    }
    fn mheaviside(&self, arg: &Expr) -> Expr {
        self.func_(Func::Heaviside, vec![arg.clone(), self.mhalf()])
    }
    fn msqrt(&self, e: &Expr) -> Expr {
        self.pow_(e, &self.mhalf())
    }
    fn mhalf(&self) -> Expr {
        self.rat(
            crate::number::Integer::ONE,
            crate::number::Integer::Small(2),
        )
    }
    fn mne(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::Unequality, a, b)
    }
    fn meq(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::Equality, a, b)
    }
    fn mlt(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::StrictLessThan, a, b)
    }
    fn mgt(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(Compound::StrictGreaterThan, a, b)
    }
    fn mand(&self, args: Vec<Expr>) -> Result<Expr> {
        self.and_or(true, args)
    }
    fn strue(&self) -> Expr {
        self.special(Special::True)
    }
    fn msimplify(&self, e: &Expr) -> Result<Expr> {
        self.simplify(e, Default::default())
    }
    fn mdiff(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        self.derivative(e, &[(x.clone(), self.one())], true)
    }
    fn mcancel(&self, e: &Expr) -> Result<Expr> {
        self.cancel(e, &[])
    }
    fn msubs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
        self.subs(e, old, new)
    }
    fn msubs_seq(&self, e: &Expr, seq: &[(Expr, Expr)]) -> Result<Expr> {
        let mut rv = e.clone();
        for (o, n) in seq {
            if o == n {
                continue;
            }
            rv = self.subs(&rv, o, n)?;
        }
        Ok(rv)
    }
    fn mxreplace(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let map: crate::hash::ExprMap<Expr> = pairs.iter().cloned().collect();
        Ok(crate::subs::xreplace(std::slice::from_ref(e), &map)?
            .pop()
            .unwrap())
    }
    fn mis_ratfn(&self, e: &Expr, syms: &[Expr]) -> bool {
        self.is_expr_kind(e, syms, crate::build_predicates::ExprKind::RationalFunction)
            == Some(true)
    }
    fn mis_poly(&self, e: &Expr, syms: &[Expr]) -> bool {
        self.is_expr_kind(e, syms, crate::build_predicates::ExprKind::Polynomial) == Some(true)
    }
    fn mis_alg(&self, e: &Expr, syms: &[Expr]) -> bool {
        self.is_expr_kind(e, syms, crate::build_predicates::ExprKind::AlgebraicExpr) == Some(true)
    }
    fn mintegral(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        self.integral_indef(f, x)
    }
    fn mpiecewise(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
        Ok(self.piecewise(pairs, true))
    }
}
