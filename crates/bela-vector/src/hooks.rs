//! What the core's generic operations do with vector nodes: rebuilding a
//! node from new arguments (`subs`, `xreplace`, ...), `doit`, and the
//! operations SymPy applies to each component of a vector or dyadic
//! (`simplify`, `trigsimp`, `factor`, `evalf`, `diff`, `conjugate`).
#[allow(unused_imports)]
use crate::prelude::*;

pub use crate::vector_class::{commutative_class, has_components, not_a_number};

use super::{Family, class, family};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HooksContext {
    /// `_add_func(*[f(v) * k for k, v in components.items()])`.
    fn map_components(&self, e: &Expr, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr>;
}

impl HooksContext for crate::Context {
    fn map_components(&self, e: &Expr, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
        let fam = family(e).expect("a vector or dyadic");
        let mut terms = Vec::new();
        for (k, v) in self.components(e)? {
            terms.push(self.vec_py_mul(&f(&v)?, &k)?);
        }
        self.basis_add(fam, &terms)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HooksContextInternal {
    /// The node of class `k` with the arguments `args`, as `func(*args)`
    /// builds it. A `CoordSys3D` keeps the names of `old` when given
    /// SymPy's arguments only.
    fn vector_rebuild(&self, old: &Node, k: Compound, args: Vec<Expr>) -> Result<Expr>;
    /// The node `n` (of class `k`) evaluated by `doit`, given its
    /// arguments after `doit`. The unevaluated products and operators
    /// evaluate from their own arguments, as their `doit` methods do;
    /// vectors and dyadics are the sums of their components after `doit`.
    fn vector_doit_node(&self, n: &Expr, k: Compound, args: Vec<Expr>) -> Result<Expr>;
    /// `v.doit(deep=False)` of a vector: the components that are
    /// unevaluated objects evaluated.
    fn vector_doit_shallow(&self, v: &Expr) -> Result<Expr>;
    /// `Add(*args)` with a vector among the arguments of the sum (the
    /// postprocessor of SymPy's `Vector`), else `sum` itself.
    fn vector_post_add(&self, sum: Expr) -> Expr;
    /// The derivative of a vector node in `s`, if it has one of its own:
    /// componentwise for vectors and dyadics, 1 or 0 for a base scalar.
    fn vector_derivative(&self, e: &Expr, s: &Expr) -> Result<Option<Expr>>;
    /// `conjugate(e)` for a vector or dyadic (a base vector is its own
    /// conjugate).
    fn vector_conjugate(&self, e: &Expr) -> Option<Result<Expr>>;
}

impl HooksContextInternal for crate::Context {
    fn vector_rebuild(&self, old: &Node, k: Compound, mut args: Vec<Expr>) -> Result<Expr> {
        let a = |i: usize| args[i].clone();
        Ok(match k {
            Compound::VectorAdd => self.basis_add(Family::Vector, &args)?,
            Compound::DyadicAdd => self.basis_add(Family::Dyadic, &args)?,
            Compound::VectorMul => self.basis_mul(Family::Vector, &args)?,
            Compound::DyadicMul => self.basis_mul(Family::Dyadic, &args)?,
            Compound::BaseVector => self.base_vector(&a(0), &a(1))?,
            Compound::BaseScalar => self.base_scalar(&a(0), &a(1))?,
            Compound::BaseDyadic => self.base_dyadic(&a(0), &a(1))?,
            Compound::Cross => self.cross_node(&a(0), &a(1))?,
            Compound::Dot => self.dot_node(&a(0), &a(1)),
            Compound::CoordSys3D => {
                let had = old.args();
                let names = had.last().filter(|_| {
                    had.len() > 2
                        && matches!(
                            had.last().unwrap().node(),
                            Node::Compound(Compound::Tuple, _)
                        )
                });
                let sympy_len = had.len() - usize::from(names.is_some());
                if let (Some(n), true) = (names, args.len() == sympy_len) {
                    args.push(n.clone());
                }
                self.vnode(k, args)
            }
            _ => self.vnode(k, args),
        })
    }
    fn vector_doit_node(&self, n: &Expr, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        let a = n.args();
        match k {
            Compound::Cross => self.cross(&a[0], &a[1]),
            Compound::Dot => self.dot(&a[0], &a[1]),
            Compound::Gradient => self.gradient(&a[0], true),
            Compound::Divergence => self.divergence(&a[0], true),
            Compound::Curl => self.curl(&a[0], true),
            Compound::Laplacian => self.laplacian(&a[0]),
            _ if has_components(n) => self.map_components(n, |v| self.doit(v)),
            _ => self.vector_rebuild(n.node(), k, args),
        }
    }
    fn vector_doit_shallow(&self, v: &Expr) -> Result<Expr> {
        if !has_components(v) {
            return Ok(v.clone());
        }
        let own_doit = |m: &Expr| {
            matches!(
                m.node(),
                Node::Compound(
                    Compound::Derivative
                        | Compound::Subs
                        | Compound::Limit
                        | Compound::Sum
                        | Compound::Product
                        | Compound::Dot
                        | Compound::Gradient
                        | Compound::Divergence
                        | Compound::Curl
                        | Compound::Laplacian,
                    _
                )
            )
        };
        if !self.components(v)?.iter().any(|(_, m)| own_doit(m)) {
            return Ok(v.clone());
        }
        self.map_components(v, |m| {
            if own_doit(m) {
                self.doit(m)
            } else {
                Ok(m.clone())
            }
        })
    }
    fn vector_post_add(&self, sum: Expr) -> Expr {
        match sum.node() {
            Node::Add(a) if a.iter().any(super::is_vector) => self.vector_add_post(sum),
            _ => sum,
        }
    }
    fn vector_derivative(&self, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        if class(e) == Some(Compound::BaseScalar) {
            return Ok(Some(if e == s { self.one() } else { self.zero() }));
        }
        if !has_components(e) {
            return Ok(None);
        }
        self.map_components(e, |v| self.diff1(v, s)).map(Some)
    }
    fn vector_conjugate(&self, e: &Expr) -> Option<Result<Expr>> {
        if class(e) == Some(Compound::BaseVector) {
            return Some(Ok(e.clone()));
        }
        if !has_components(e) {
            return None;
        }
        Some(self.map_components(e, |v| Ok(self.func_(Func::Conjugate, vec![v.clone()]))))
    }
}
