//! Behaviour that a subsystem attaches to opaque classes it registers
//! (quantum's states and operators are opaque nodes, possibly Python
//! subclasses whose `OpaqueDef` is the binding's).

use crate::expr::{Context, Expr};
use crate::kind::Kind;
use crate::opaque::OpaqueClass;

/// Bits of [`OpaqueClass::ext_flags`]: which hooks of the class's
/// [`OpaqueExt`] apply. The kernel tests a bit before any call.
pub mod opaque_flags {
    /// A product with a factor of this class is postprocessed (SymPy's
    /// `_constructor_postprocessor_mapping` for `Mul`).
    pub const POSTPROCESS_MUL: u32 = 1 << 0;
    /// A power with this base or exponent is postprocessed.
    pub const POSTPROCESS_POW: u32 = 1 << 1;
    /// `_eval_transpose` returns the instance itself.
    pub const SELF_TRANSPOSE: u32 = 1 << 2;
    /// `Derivative` of an instance evaluates (the class has `_eval_derivative`).
    pub const DERIVATIVE: u32 = 1 << 3;
    /// `cls(*args)` goes through the subsystem's native constructor.
    pub const NATIVE_NEW: u32 = 1 << 4;
    /// An instance is a `Function` (`is_Function`; printed as one).
    pub const FUNCTION: u32 = 1 << 5;
}

/// The hooks; each default is "not handled here".
pub trait OpaqueExt: Send + Sync + 'static {
    /// Postprocess `mul` (a `Mul` with a factor flagged `POSTPROCESS_MUL`).
    fn postprocess_mul(&self, cx: &Context, mul: &Expr) -> crate::Result<Expr>;
    /// Postprocess `pow` (a `Pow` with an operand flagged `POSTPROCESS_POW`).
    fn postprocess_pow(&self, cx: &Context, pow: &Expr) -> crate::Result<Expr>;
    /// `_eval_power`.
    fn power(&self, _cx: &Context, _base: &Expr, _exp: &Expr) -> Option<Expr> {
        None
    }
    /// `_eval_conjugate`.
    fn conjugate(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }
    /// `_eval_adjoint`.
    fn adjoint(&self, _cx: &Context, _e: &Expr) -> Option<crate::Result<Expr>> {
        None
    }
    /// `_eval_derivative` (classes flagged `DERIVATIVE`).
    fn derivative(&self, _cx: &Context, _e: &Expr, _s: &Expr) -> Option<crate::Result<Expr>> {
        None
    }
    /// `doit()` of a node with its arguments already evaluated.
    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> crate::Result<Expr>;
    /// `kind`.
    fn kind(&self, _e: &Expr) -> Option<Kind> {
        None
    }
    /// The equality key of an instance (`_hashable_content`), when the class
    /// has its own; `Some(None)` when it has one but these arguments give none.
    fn eq_key(&self, _cx: &Context, _class: &OpaqueClass, _args: &[Expr]) -> Option<Option<Expr>> {
        None
    }
    /// `cls(*args)` for a class flagged `NATIVE_NEW`.
    fn construct(&self, cx: &Context, class: &OpaqueClass, args: Vec<Expr>) -> crate::Result<Expr>;
}

/// The error SymPy raises when a power's postprocessor returned `None` and
/// the operation then used it.
pub const POW_IS_NONE: &str = "unsupported operand type(s) for *: 'Pow' and 'NoneType'";

/// The extension of `e`'s class, with its flags, when `e` is an instance of
/// a class a subsystem registered.
#[inline]
pub fn of(e: &Expr) -> Option<(&'static dyn OpaqueExt, u32)> {
    match e.node() {
        crate::Node::Opaque(c, _) => c.ext().map(|x| (x, c.ext_flags())),
        _ => None,
    }
}

/// Whether `e` is an instance of a class with flag `flag`.
#[inline]
pub fn has(e: &Expr, flag: u32) -> bool {
    match e.node() {
        crate::Node::Opaque(c, _) => c.ext_flags() & flag != 0,
        _ => false,
    }
}

/// The extension that postprocesses a product with these factors.
#[inline]
pub fn mul_postprocessor(factors: &[Expr]) -> Option<&'static dyn OpaqueExt> {
    factors.iter().find_map(|a| match a.node() {
        crate::Node::Opaque(c, _) if c.ext_flags() & opaque_flags::POSTPROCESS_MUL != 0 => c.ext(),
        _ => None,
    })
}

/// The extension that postprocesses a power with this base and exponent.
#[inline]
pub fn pow_postprocessor(base: &Expr, exp: &Expr) -> Option<&'static dyn OpaqueExt> {
    [base, exp].into_iter().find_map(|a| match a.node() {
        crate::Node::Opaque(c, _) if c.ext_flags() & opaque_flags::POSTPROCESS_POW != 0 => c.ext(),
        _ => None,
    })
}

/// The extension of `e`'s class when the class has `flag`.
#[inline]
pub fn flagged(e: &Expr, flag: u32) -> Option<&'static dyn OpaqueExt> {
    match e.node() {
        crate::Node::Opaque(c, _) if c.ext_flags() & flag != 0 => c.ext(),
        _ => None,
    }
}
