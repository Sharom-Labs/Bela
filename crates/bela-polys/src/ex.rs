//! SymPy's `EX` domain (`ExpressionDomain`): coefficients that are arbitrary
//! expressions. The expression arithmetic lives in `bela-core`, which
//! implements [`ExBackend`]; this crate only sees opaque [`ExElem`]s.

use std::any::Any;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;

use crate::domain::{Coef, Dom, PResult};
use crate::rings::SPoly;

/// An expression held by an `EX` element.
pub trait ExObj: Send + Sync + fmt::Debug + 'static {
    fn as_any(&self) -> &dyn Any;
    /// Structural equality (`f.ex == g.ex`).
    fn eq_dyn(&self, other: &dyn ExObj) -> bool;
    fn hash_dyn(&self) -> u64;
    /// `not bool(f)`: `f.ex.is_zero` is true.
    fn is_zero(&self) -> bool;
    /// Python's `<`/`==` on elements: by `sort_key`.
    fn sort_cmp(&self, other: &dyn ExObj) -> std::cmp::Ordering;
    /// For the generator of an algebraic field: `bool(K.to_sympy(a) < 0)`
    /// for the element with coefficients `rep` (over `QQ`, highest degree
    /// first), or `None` when the generator isn't a comparable real number.
    fn alg_is_negative(&self, _rep: &[num_rational::BigRational]) -> Option<bool> {
        None
    }
}

/// An element of `EX` (SymPy's `ExpressionDomain.Expression`).
#[derive(Clone)]
pub struct ExElem(pub Arc<dyn ExObj>);

impl PartialEq for ExElem {
    fn eq(&self, o: &ExElem) -> bool {
        self.0.eq_dyn(&*o.0)
    }
}

impl Eq for ExElem {}

impl Hash for ExElem {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash_dyn().hash(h);
    }
}

impl fmt::Debug for ExElem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EX({:?})", self.0)
    }
}

/// The operations of `ExpressionDomain` and its elements.
pub trait ExBackend: Send + Sync + 'static {
    /// Identifies the backend (two `EX` domains are equal when their
    /// backends are).
    fn id(&self) -> usize;
    fn int_elem(&self, n: &BigInt) -> ExElem;
    fn rat_elem(&self, r: &BigRational) -> ExElem;
    /// `K0.to_sympy(a)` for a polynomial ring element.
    fn poly_elem(&self, p: &SPoly) -> ExElem;
    /// `K0.to_sympy(a)` for an element `a` of `k0`.
    fn coef_elem(&self, a: &Coef, k0: &Dom) -> ExElem;
    /// `K1.from_sympy(a.ex)` for `K1` in `ZZ` or `QQ`.
    fn to_ground(&self, a: &ExElem, k: &Dom) -> PResult<Coef>;
    fn add(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn sub(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn mul(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn div(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn neg(&self, a: &ExElem) -> ExElem;
    fn abs(&self, a: &ExElem) -> ExElem;
    fn pow(&self, a: &ExElem, n: usize) -> ExElem;
    /// `not bool(a)`: the expression is known to be zero.
    fn is_zero(&self, a: &ExElem) -> bool;
    fn is_negative(&self, a: &ExElem) -> bool;
    fn is_positive(&self, a: &ExElem) -> bool;
    fn is_nonnegative(&self, a: &ExElem) -> bool;
    fn is_nonpositive(&self, a: &ExElem) -> bool;
    /// `a < b` by sort keys.
    fn lt(&self, a: &ExElem, b: &ExElem) -> bool;
    fn numer(&self, a: &ExElem) -> ExElem;
    fn denom(&self, a: &ExElem) -> ExElem;
    fn lcm(&self, a: &ExElem, b: &ExElem) -> ExElem;
    /// `EXRAW`'s arithmetic: the operations without simplification.
    fn raw_add(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn raw_sub(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn raw_mul(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn raw_div(&self, a: &ExElem, b: &ExElem) -> ExElem;
    fn raw_pow(&self, a: &ExElem, n: usize) -> ExElem;
    /// `bool(a < b)` on the raw expressions, not structural sort keys.
    fn raw_lt(&self, a: &ExElem, b: &ExElem) -> PResult<bool>;
}

/// The `EX` domain, with the backend that computes in it.
#[derive(Clone)]
pub struct ExDomain(pub Arc<dyn ExBackend>);

impl PartialEq for ExDomain {
    fn eq(&self, o: &ExDomain) -> bool {
        self.0.id() == o.0.id()
    }
}

impl Eq for ExDomain {}

impl Hash for ExDomain {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.id().hash(h);
    }
}

impl fmt::Debug for ExDomain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EX")
    }
}
