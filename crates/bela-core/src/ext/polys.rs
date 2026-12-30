//! What the kernel needs of the polys subsystem (`crate::polys`, the crate
//! `bela-polytools` after its peel): the class behaviour of the heads it
//! names (`Poly`, `PurePoly`, `CRootOf`, `RootSum`) and the few polynomial
//! algorithms that SymPy's core imports lazily (`gcd` in `Mod.eval`,
//! `cancel`/`ratsimp` in `log.eval`, `minimal_polynomial` in
//! `Expr.equals`, ...). The polys subsystem registers the implementation
//! ([`register`]) from its `install()`, which the bindings call at
//! start-up and the polys constructors call before building a node.
//!
//! Missing polynomial dispatch records a named internal configuration error,
//! including probes whose normal registered-provider result can be None/false.
//! Optional cache cleanup uses a separate installed-only accessor.
//!
//! Also here: structural helpers that moved down from polys because
//! kernel code uses them (head tests, `RootSum`'s free symbols, the error
//! classification of `minimal_polynomial`, `isinstance(e, Expr)`).

use std::sync::OnceLock;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};

type SparseTerms = Vec<(Vec<crate::Integer>, Expr)>;

/// The polys subsystem's side of the kernel's polys hooks. Every method
/// has a default for an uninstalled subsystem.
pub trait Polys: Send + Sync + 'static {
    // -- Class behaviour of `Poly`/`PurePoly`, `CRootOf` and `RootSum`.

    /// `func(*args)` of a node with head `k` (`Poly`, `PurePoly`,
    /// `CRootOf` or `RootSum`).
    fn rebuild(&self, cx: &Context, k: Compound, args: &[Expr]) -> Result<Expr> {
        let _ = (cx, args);
        Err(not_installed(k.name()))
    }

    /// `_eval_subs` of a `CRootOf`, `Poly` or `PurePoly` node.
    fn eval_subs(&self, cx: &Context, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        let _ = (cx, e, old, new);
        Err(not_installed("_eval_subs"))
    }

    /// `Poly._eval_derivative` (`None`: `s` is not a generator).
    fn poly_derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
        let _ = (cx, e, s);
        Err(not_installed("Poly.diff"))
    }

    /// `RootSum._eval_derivative`.
    fn rootsum_derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Result<Expr> {
        let _ = (cx, e, s);
        Err(not_installed("RootSum.diff"))
    }

    /// `RootSum.doit()`.
    fn rootsum_doit(&self, cx: &Context, e: &Expr) -> Result<Expr> {
        let _ = (cx, e);
        Err(not_installed("RootSum.doit"))
    }

    /// `_eval_evalf` of a `CRootOf` or `RootSum` (`None`: unevaluated).
    fn evalf(&self, cx: &Context, e: &Expr, prec: i64) -> Option<Expr> {
        let _ = (cx, e, prec);
        None
    }

    /// `CRootOf._eval_is_eq(lhs, rhs)`, either side a `CRootOf`.
    fn crootof_is_eq(&self, cx: &Context, lhs: &Expr, rhs: &Expr) -> Option<Option<bool>> {
        let _ = (cx, lhs, rhs);
        None
    }

    /// `CRootOf._eval_conjugate`.
    fn crootof_conjugate(&self, cx: &Context, e: &Expr) -> Result<Expr> {
        let _ = (cx, e);
        Err(not_installed("CRootOf.conjugate"))
    }

    /// `CRootOf._eval_is_real`.
    fn crootof_is_real(&self, cx: &Context, e: &Expr) -> Result<bool> {
        let _ = (cx, e);
        Err(not_installed("CRootOf.is_real"))
    }

    /// `CRootOf._eval_is_imaginary`.
    fn crootof_is_imaginary(&self, cx: &Context, e: &Expr) -> Result<bool> {
        let _ = (cx, e);
        Err(not_installed("CRootOf.is_imaginary"))
    }

    /// `a op b` (`op` one of `+ - * /`) with a `Poly` operand, as the
    /// poly's `__op__`/`__rop__` gives it (for `AccumBounds`).
    fn poly_binop(&self, cx: &Context, op: char, a: &Expr, b: &Expr) -> Result<Expr> {
        let _ = (cx, op, a, b);
        Err(not_installed("Poly arithmetic"))
    }

    /// `RootSum(expr, func, x, auto, quadratic)` (the parser's `RootSum`).
    fn rootsum_new(
        &self,
        cx: &Context,
        expr: &Expr,
        func: Option<&Expr>,
        x: Option<&Expr>,
        auto: bool,
        quadratic: bool,
    ) -> Result<Expr> {
        let _ = (cx, expr, func, x, auto, quadratic);
        Err(not_installed("RootSum"))
    }

    /// Empty the `CRootOf` interval caches (`clear_caches`).
    fn clear_caches(&self) {}

    // -- Algorithms SymPy's core imports from polys.

    /// `gcd(f, g, *gens)`.
    fn gcd(&self, cx: &Context, f: &Expr, g: &Expr, gens: &[Expr]) -> Result<Expr> {
        let _ = (cx, f, g, gens);
        Err(not_installed("gcd"))
    }

    /// `cancel(e, *gens)`.
    fn cancel(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        let _ = (cx, e, gens);
        Err(not_installed("cancel"))
    }

    /// `ratsimp(e)`.
    fn ratsimp(&self, cx: &Context, e: &Expr) -> Result<Expr> {
        let _ = (cx, e);
        Err(not_installed("ratsimp"))
    }

    /// `factor(e, *gens)`.
    fn factor(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        let _ = (cx, e, gens);
        Err(not_installed("factor"))
    }

    /// `minimal_polynomial(ex, compose=True)` over the default domain, with
    /// its variable: `(polynomial, x)`.
    fn minimal_polynomial(&self, cx: &Context, ex: &Expr) -> Result<(Expr, Expr)> {
        let _ = (cx, ex);
        Err(not_installed("minimal_polynomial"))
    }

    /// `minimal_polynomial(e).is_Symbol` for the assumption system (`None`
    /// when unknown, or on a nested call).
    fn minpoly_is_zero(&self, cx: &Context, e: &Expr) -> Option<bool> {
        let _ = (cx, e);
        None
    }

    /// The real roots of `e` as a polynomial in `x`: `Ok(roots)` isolated
    /// (`real_roots(Poly(e, x))`, multiplicities dropped), else `Err(roots)`
    /// with every root `roots(e, x)` finds, real or not (the caller keeps
    /// the real ones). `None` when `e` is not a polynomial in `x` or the
    /// roots are not found.
    fn univariate_roots(
        &self,
        cx: &Context,
        e: &Expr,
        x: &Expr,
    ) -> Option<std::result::Result<Vec<Expr>, Vec<Expr>>> {
        let _ = (cx, e, x);
        None
    }

    /// `Poly(e, *gens).all_coeffs()`.
    fn all_coeffs(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Vec<Expr>> {
        let _ = (cx, e, gens);
        Err(not_installed("Poly.all_coeffs"))
    }

    // prep-polysinv: series asks polynomial tools for polynomial degree.
    fn degree_in(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
        let _ = (cx, e, x);
        Err(not_installed("degree"))
    }

    // prep-polysfinal: polynomial-heavy consumers live with polynomial tools.
    fn hypersimp(&self, cx: &Context, f: &Expr, k: &Expr) -> Result<Option<Expr>> {
        let _ = (cx, f, k);
        Err(not_installed("hypersimp"))
    }

    fn hypersimilar(&self, cx: &Context, f: &Expr, g: &Expr, k: &Expr) -> Result<bool> {
        let _ = (cx, f, g, k);
        Err(not_installed("hypersimilar"))
    }

    fn sqrtdenest(&self, cx: &Context, e: &Expr, max_iter: usize) -> Result<Expr> {
        let _ = (cx, e, max_iter);
        Err(not_installed("sqrtdenest"))
    }

    fn sqrt_match(&self, cx: &Context, e: &Expr) -> Result<Vec<Expr>> {
        let _ = (cx, e);
        Err(not_installed("sqrt_match"))
    }

    fn sqrt_numeric_denest(
        &self,
        cx: &Context,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> Option<Expr> {
        let _ = (cx, a, b, r, d2);
        None
    }

    fn sqrt_biquadratic_denest(
        &self,
        cx: &Context,
        e: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> Result<Option<Expr>> {
        let _ = (cx, e, a, b, r, d2);
        Err(not_installed("sqrt_biquadratic_denest"))
    }

    fn nthroot(&self, cx: &Context, e: &Expr, n: &Expr, max_len: usize, prec: i64) -> Result<Expr> {
        let _ = (cx, e, n, max_len, prec);
        Err(not_installed("nthroot"))
    }

    fn together(&self, cx: &Context, e: &Expr) -> Expr {
        let _ = cx;
        crate::build::func::raise_eval(not_installed("together"));
        e.clone()
    }

    fn polynomial_expr(&self, cx: &Context, e: &Expr, gens: &[Expr]) -> Result<Expr> {
        let _ = (cx, e, gens);
        Err(not_installed("Poly.as_expr"))
    }

    fn polynomial_terms(
        &self,
        cx: &Context,
        e: &Expr,
        gens: &[Expr],
    ) -> Result<Vec<(Vec<usize>, Expr)>> {
        let _ = (cx, e, gens);
        Err(not_installed("Poly.terms"))
    }

    fn polynomial_cancel(
        &self,
        cx: &Context,
        n: &Expr,
        d: &Expr,
        gens: &[Expr],
    ) -> Result<(Expr, Expr, Expr)> {
        let _ = (cx, n, d, gens);
        Err(not_installed("Poly.cancel"))
    }

    fn apart(&self, cx: &Context, e: &Expr, x: Option<&Expr>, full: bool) -> Result<Expr> {
        let _ = (cx, e, x, full);
        Err(not_installed("apart"))
    }

    fn gcd_list(&self, cx: &Context, seq: &[Expr]) -> Result<Expr> {
        let _ = (cx, seq);
        Err(not_installed("gcd_list"))
    }

    fn efficient_coeffs(&self, cx: &Context, e: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>> {
        let _ = (cx, e, x);
        Err(not_installed("poly coefficients"))
    }

    fn sparse_dicts(
        &self,
        cx: &Context,
        exprs: &[Expr],
        gens: &[Expr],
    ) -> Result<Vec<SparseTerms>> {
        let _ = (cx, exprs, gens);
        Err(not_installed("sparse polynomial conversion"))
    }

    fn decompogen(&self, cx: &Context, f: &Expr, symbol: &Expr) -> Result<Vec<Expr>> {
        let _ = (cx, f, symbol);
        Err(not_installed("decompogen"))
    }

    fn delta_expand_rule(&self, cx: &Context, d: &Expr, x: &Expr) -> Result<Expr> {
        let _ = (cx, d, x);
        Err(not_installed("DiracDelta.expand"))
    }

    fn algebraic_number_value(&self, e: &Expr) -> Option<Expr> {
        let _ = e;
        None
    }

    fn algebraic_coeffs(&self, cx: &Context, root: &Expr, coeffs: &[Expr]) -> Option<Vec<Expr>> {
        let _ = (cx, root, coeffs);
        None
    }

    fn poly_str(&self, cx: &Context, e: &Expr) -> Result<String> {
        let _ = (cx, e);
        Err(not_installed("Poly.str"))
    }

    fn rational_polynomial(&self, cx: &Context, e: &Expr, variables: &[Expr]) -> bool {
        let _ = (cx, e, variables);
        false
    }

    fn named_poly_expr(
        &self,
        cx: &Context,
        kind: crate::orthopoly_data::OrthoKind,
        n: &Expr,
        x: Option<&Expr>,
        params: &[Expr],
    ) -> Result<Expr> {
        let _ = (cx, kind, n, x, params);
        Err(not_installed("named_poly"))
    }

    fn named_poly_derivative(
        &self,
        cx: &Context,
        kind: crate::orthopoly_data::OrthoKind,
        n: &Expr,
        x: &Expr,
        params: &[Expr],
        order: usize,
    ) -> Result<Expr> {
        let _ = (cx, kind, n, x, params, order);
        Err(not_installed("named_poly.diff"))
    }

    fn solve_inequality(&self, cx: &Context, ie: &Expr, s: &Expr, linear: bool) -> Result<Expr> {
        let _ = (cx, ie, s, linear);
        Err(not_installed("solve_inequality"))
    }

    fn reduce_rational_inequalities(
        &self,
        cx: &Context,
        exprs: &[Vec<crate::build::inequality_types::RatItem>],
        gv: &Expr,
        relational: bool,
    ) -> Result<Expr> {
        let _ = (cx, exprs, gv, relational);
        Err(not_installed("reduce_rational_inequalities"))
    }
}

struct Uninstalled;

impl Polys for Uninstalled {}

static POLYS: OnceLock<&'static dyn Polys> = OnceLock::new();

/// Register the polys subsystem (the first registration wins).
pub fn register(p: &'static dyn Polys) {
    let _ = POLYS.set(p);
}

/// The registered polys subsystem (defaults when none is installed).
#[inline]
pub fn polys() -> &'static dyn Polys {
    match POLYS.get() {
        Some(p) => *p,
        None => {
            let _ = super::required::missing("bela-polytools", "polynomial methods");
            &Uninstalled
        }
    }
}

fn not_installed(what: &str) -> Error {
    Error::Unsupported(format!("{what}: the polys subsystem is not installed"))
}

// -- Structural helpers moved down from polys.

/// Whether `e` is a `Poly` or `PurePoly` node.
pub fn is_poly_node(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(Compound::Poly | Compound::PurePoly, _)
    )
}

/// Whether `e` is a `PurePoly` node.
pub fn is_pure_poly_node(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::PurePoly, _))
}

/// Whether `e` is a `CRootOf` node.
pub fn is_rootof(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::CRootOf, _))
}

/// Whether `RootSum(*a)` has free symbols: those of the polynomial other
/// than its generator, or those of the `Lambda`.
pub fn rootsum_has_free_symbols(a: &[Expr]) -> bool {
    if has_free_except(&a[0], &a[2]) {
        return true;
    }
    match a[1].node() {
        Node::Compound(Compound::Lambda, l) => match l[0].args().first() {
            Some(v) => has_free_except(&l[1], v),
            None => !l[1].is_constant(),
        },
        _ => !a[1].is_constant(),
    }
}

/// Whether `e` has a free symbol other than `bound`.
fn has_free_except(e: &Expr, bound: &Expr) -> bool {
    let mut seen = crate::hash::ExprSet::default();
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        if e.is_constant() || e == bound || !seen.insert(e.clone()) {
            continue;
        }
        if matches!(e.node(), Node::Symbol(_)) {
            return true;
        }
        stack.extend(e.args());
    }
    false
}

/// Whether `minimal_polynomial` failed because its argument is not
/// algebraic or the case is not implemented (`equals` is then undecided).
pub fn is_not_algebraic_or_impl(e: &Error) -> bool {
    match e {
        Error::Unsupported(_) => true,
        Error::Polynomial(m) => m.starts_with("NotAlgebraic"),
        _ => false,
    }
}

/// Whether SymPy's `isinstance(e, Expr)` fails: relationals, booleans and
/// `Tuple`.
pub fn not_an_expr(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(k, _) => {
            k.is_relational()
                || k.is_boolean()
                || k.is_set()
                || matches!(
                    k,
                    Compound::Tuple | Compound::TupleArg | Compound::ExprCondPair
                )
        }
        Node::Special(s) => s.is_boolean(),
        _ => false,
    }
}

/// Optional cache cleanup: absent polynomial tools own no interval caches.
pub(crate) fn clear_installed_caches() {
    if let Some(provider) = POLYS.get() {
        provider.clear_caches();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Func};

    #[test]
    fn free_symbols_of_deep_and_shared_bodies() {
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let deep = (0..100_000).fold(x.clone(), |e, _| {
            c.intern(Node::Func(Func::Sin, [e].into()))
        });
        assert!(!has_free_except(&deep, &x));
        assert!(has_free_except(&deep, &y));
        // 2^200 paths to one symbol.
        let shared = (0..200).fold(x.clone(), |e, _| {
            c.intern(Node::Compound(Compound::Tuple, [e.clone(), e].into()))
        });
        assert!(!has_free_except(&shared, &x));
        assert!(has_free_except(&shared, &y));
    }
}
