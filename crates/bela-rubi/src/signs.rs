//! The signs that the caller has declared for the parameters, for Rubi's `GtQ`
//! and the like. Rubi itself knows the signs of numbers only.
use bela_core::assume::{Fact, ask};
use bela_core::traverse::post_order;
use bela_core::{Context, Expr, Node};
use std::cell::RefCell;

/// The parameters of the integrand that say something about signs, and those in
/// its exponents.
#[derive(Default)]
struct Parameters {
    declared: Vec<Expr>,
    exponents: Vec<Expr>,
}

thread_local! {
    static PARAMETERS: RefCell<Parameters> = RefCell::default();
}

/// Run `f` with the signs of the parameters of `integrand`. The sign of an
/// exponent isn't one of them: rules that lower an exponent as long as it is
/// positive never come to an end with a symbol.
pub(crate) fn with_signs<T>(c: &Context, integrand: &Expr, x: &Expr, f: impl FnOnce() -> T) -> T {
    struct Restore(Parameters);
    impl Drop for Restore {
        fn drop(&mut self) {
            PARAMETERS.set(std::mem::take(&mut self.0));
        }
    }
    let mut known = Parameters::default();
    for n in post_order(std::slice::from_ref(integrand)) {
        if let Node::Pow([_, exponent]) = n.node() {
            known.exponents.extend(c.free_symbols(exponent));
        }
    }
    known.exponents.retain(|s| s != x);
    known.declared.extend(c.free_symbols(integrand));
    known.declared.retain(|s| {
        s != x && !known.exponents.contains(s) && ask(s, Fact::ExtendedReal) == Some(true)
    });
    let _restore = Restore(PARAMETERS.replace(known));
    f()
}

/// Whether the declared signs show `fact` for `p - q`.
///
/// `PosQ` doesn't ask for them: it chooses between two forms that are both right,
/// and hardly any answer gets shorter by it.
pub(crate) fn hold(c: &Context, p: &Expr, q: &Expr, fact: Fact) -> bool {
    let meant = PARAMETERS.with_borrow(|known| {
        if known.declared.is_empty() {
            return false;
        }
        let mut symbols = c.free_symbols(p);
        symbols.extend(c.free_symbols(q));
        symbols.iter().any(|s| known.declared.contains(s))
            && !symbols.iter().any(|s| known.exponents.contains(s))
    });
    let holds = |e: &Expr| ask(e, fact) == Some(true);
    meant
        && if q.is_zero() {
            holds(p)
        } else {
            holds(&c.sub_(p, q))
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What holds with the signs of `a > 0`, `b < 0`, and a plain `u`.
    #[test]
    fn only_declared_signs_of_coefficients_count() {
        let c = Context::new();
        let symbol = |name: &str, fact: Fact| c.symbol_with(name, &[(fact, true)]).unwrap();
        let (a, b) = (symbol("a", Fact::Positive), symbol("b", Fact::Negative));
        let n = symbol("n", Fact::Positive);
        let (x, u, zero) = (c.symbol("x"), c.symbol("u"), c.int(0));
        let positive = |e: &Expr| hold(&c, e, &zero, Fact::ExtendedPositive);
        let integrand = c.mul_(vec![a.clone(), b.clone(), u.clone(), c.pow_(&x, &n)]);
        // Not outside of an integral.
        assert!(!positive(&a));
        with_signs(&c, &integrand, &x, || {
            assert!(positive(&a) && !positive(&b));
            assert!(positive(&c.div_(&c.int(-3), &b)));
            assert!(hold(&c, &b, &a, Fact::ExtendedNegative));
            // The sign of a sum or of another symbol stays open.
            assert!(!positive(&c.add_(vec![a.clone(), b.clone()])));
            assert!(!positive(&u) && !positive(&c.mul_(vec![a.clone(), u.clone()])));
            // An exponent, and what isn't in the integrand.
            assert!(!positive(&n) && !positive(&symbol("k", Fact::Positive)));
        });
        assert!(!positive(&a));
    }
}
