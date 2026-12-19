//! The expression operations the module is written in, as SymPy's methods
//! do them (`e.subs([...])`, `e.diff(x)`, `simplify(e)`, `e.atoms(cls)`).

use super::{Dg, Role, value_error};
use crate::build_simplify::SimplifyOpts;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func};
use crate::function::FunctionHead;
use crate::hash::ExprSet;
use crate::traverse::post_order;

impl Dg<'_> {
    /// `e.subs([(old, new), ...])`: the pairs applied in order.
    pub(crate) fn subs_seq(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut rv = e.clone();
        for (old, new) in pairs {
            if old != new {
                rv = self.c.subs(&rv, old, new)?;
            }
        }
        Ok(rv)
    }

    /// `e.subs(list(zip(olds, news)))`.
    pub(crate) fn subs_zip(&self, e: &Expr, olds: &[Expr], news: &[Expr]) -> Result<Expr> {
        let pairs: Vec<(Expr, Expr)> = olds.iter().cloned().zip(news.iter().cloned()).collect();
        self.subs_seq(e, &pairs)
    }

    /// `e.diff(x)`.
    pub(crate) fn diff(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        self.c.derivative(e, &[(x.clone(), self.c.one())], true)
    }

    /// `simplify(e)`.
    pub(crate) fn simplify(&self, e: &Expr) -> Result<Expr> {
        self.c.simplify(e, SimplifyOpts::default())
    }

    /// The distinct nodes of `role` in `e` (SymPy's `e.atoms(cls)`), in a
    /// fixed order.
    pub(crate) fn atoms(&self, e: &Expr, role: Role) -> Vec<Expr> {
        post_order(std::slice::from_ref(e))
            .into_iter()
            .filter(|n| self.is(n, role))
            .collect()
    }

    /// `e.atoms(BaseScalarField, BaseVectorField)`'s coordinate systems
    /// (SymPy's `_find_coords`), in a fixed order.
    pub fn find_coords(&self, e: &Expr) -> Vec<Expr> {
        let mut seen = ExprSet::default();
        let mut out = vec![];
        for n in post_order(std::slice::from_ref(e)) {
            if self.role(&n).is_some_and(Role::is_coord_field) {
                let cs = n.args()[0].clone();
                if seen.insert(cs.clone()) {
                    out.push(cs);
                }
            }
        }
        out
    }

    /// `Function(name)(arg)`.
    pub(crate) fn apply_undefined(&self, name: &str, arg: &Expr) -> Result<Expr> {
        let head = FunctionHead::undefined(name, &[])?;
        self.c.apply(&head, std::slice::from_ref(arg))
    }

    /// `factorial(n)`.
    pub(crate) fn factorial(&self, n: usize) -> Result<Expr> {
        self.c.func(Func::Factorial, &[self.c.integer(n as i64)])
    }

    /// `a * b`.
    pub(crate) fn mul2(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.c.mul([a.clone(), b.clone()])
    }

    /// `a + b`.
    pub(crate) fn add2(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.c.add([a.clone(), b.clone()])
    }

    /// `n * e` for a small integer `n`.
    pub(crate) fn times(&self, n: i64, e: &Expr) -> Result<Expr> {
        self.c.mul([self.c.integer(n), e.clone()])
    }
}

/// The value of an integer expression (a coordinate index, a dimension).
pub(crate) fn as_index(e: &Expr) -> Result<usize> {
    e.as_number()
        .and_then(|n| n.as_integer())
        .and_then(|i| i.to_i64())
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(|| Error::Type(format!("{e} is not a valid index")))
}

/// SymPy's `if e:` for an argument that may be `None`: false for `None`
/// and a numeric zero.
pub(crate) fn truthy(e: Option<&Expr>) -> bool {
    e.is_some_and(|e| !e.as_number().is_some_and(crate::Number::is_zero))
}

/// The expression of a slot that must hold one.
pub(crate) fn filled(s: &Option<Expr>) -> Result<&Expr> {
    s.as_ref()
        .ok_or_else(|| Error::Attribute("'NoneType' object has no attribute 'rcall'".into()))
}

/// The arguments of a `Tuple`.
pub(crate) fn tuple_items(e: &Expr) -> Result<&[Expr]> {
    match e.node() {
        crate::Node::Compound(crate::Compound::Tuple, a) => Ok(a),
        _ => Err(value_error(format!("{e} is not a Tuple"))),
    }
}
