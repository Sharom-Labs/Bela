//! The polys setting kept in the memo flags (`Flags`): where a
//! generator that is a power kept whole may stand for its base. Here
//! rather than in polys because every memo key hashes it.

/// Where a power kept whole (see polys' `poly_power_inferred`) gives the
/// answer its base would.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeptPowers {
    /// Nowhere: factoring, square-free decomposition, roots, resultants
    /// and the rest depend on the degrees (`x**n - 1` has more factors and
    /// roots than `X - 1`).
    Fail,
    /// When its base is no other generator's: `gcd(f(x**n), g(x**n)) =
    /// gcd(f, g)(x**n)`, so `cancel` gives the same answer for `p(X)` as
    /// for `p(x**n)`, but `x**(2**40) - 1` and `x**2 - 1` are not coprime.
    Independent,
    /// Always: an algorithm that only collects terms (`cancel` of a
    /// polynomial).
    Any,
}
