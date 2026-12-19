"""SymPy's ``sympy.ntheory.residue_ntheory``: multiplicative orders,
primitive roots, power residues and roots, discrete logarithms and
polynomial congruences (computed in Rust)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "binomial_mod",
    "discrete_log",
    "is_nthpow_residue",
    "is_primitive_root",
    "is_quad_residue",
    "jacobi_symbol",
    "legendre_symbol",
    "mobius",
    "n_order",
    "nthroot_mod",
    "polynomial_congruence",
    "primitive_root",
    "quadratic_congruence",
    "quadratic_residues",
    "sqrt_mod",
    "sqrt_mod_iter",
]


def _ints(xs):
    return [int(x) for x in xs]


n_order = _r._native_function("n_order", sys.modules[__name__])


def _primitive_root_prime_iter(p):
    """The primitive roots of the odd prime ``p``, the least first."""
    roots = _r.nt_primitive_root_iter(p, 1, False)
    while batch := roots.next_batch():
        yield from batch


def _primitive_root_prime_power_iter(p, e):
    """The primitive roots of ``p**e``."""
    roots = _r.nt_primitive_root_iter(p, e, False)
    while batch := roots.next_batch():
        yield from batch


def _primitive_root_prime_power2_iter(p, e):
    """The primitive roots of ``2*p**e``."""
    roots = _r.nt_primitive_root_iter(p, e, True)
    while batch := roots.next_batch():
        yield from batch


primitive_root = _r._native_function("primitive_root", sys.modules[__name__])


is_primitive_root = _r._native_function("is_primitive_root", sys.modules[__name__])


def _sqrt_mod_tonelli_shanks(a, p):
    """A square root of ``a`` modulo the odd prime ``p``."""
    return int(_r.nt_sqrt_mod_prime_power(a, p, 1)[0])


def _sqrt_mod_prime_power(a, p, k):
    """The sorted square roots of ``a`` (prime to ``p``) modulo ``p**k``, or
    None."""
    rv = _r.nt_sqrt_mod_prime_power(a, p, k)
    return None if rv is None else _ints(rv)


sqrt_mod = _r._native_function("sqrt_mod", sys.modules[__name__])


sqrt_mod_iter = _r._native_function("sqrt_mod_iter", sys.modules[__name__])


is_quad_residue = _r._native_function("is_quad_residue", sys.modules[__name__])


is_nthpow_residue = _r._native_function("is_nthpow_residue", sys.modules[__name__])


def _nthroot_mod_prime_power(a, n, p, k):
    """The sorted ``n``th roots of ``a`` modulo ``p**k``."""
    return _ints(_r.nt_nthroot_mod_prime_power(a, n, p, k))


nthroot_mod = _r._native_function("nthroot_mod", sys.modules[__name__])


quadratic_residues = _r._native_function("quadratic_residues", sys.modules[__name__])


legendre_symbol = _r._native_function("legendre_symbol", sys.modules[__name__])


jacobi_symbol = _r._native_function("jacobi_symbol", sys.modules[__name__])


mobius = _r._native_function("mobius", sys.modules[__name__])


def _discrete_log_trial_mul(n, a, b, order=None):
    return int(_r.nt_discrete_log_trial_mul(n, a, b, order))


def _discrete_log_shanks_steps(n, a, b, order=None):
    return int(_r.nt_discrete_log_shanks_steps(n, a, b, order))


def _discrete_log_pollard_rho(n, a, b, order=None, retries=10, rseed=None):
    return int(_r.nt_discrete_log_pollard_rho(n, a, b, order, retries, rseed or 0))


def _discrete_log_index_calculus(n, a, b, order, rseed=None):
    return int(_r.nt_discrete_log_index_calculus(n, a, b, order, rseed or 0))


def _discrete_log_pohlig_hellman(n, a, b, order=None, order_factors=None):
    if order_factors is not None:
        order_factors = list(dict(order_factors).items())
    return int(_r.nt_discrete_log_pohlig_hellman(n, a, b, order, order_factors))


discrete_log = _r._native_function("discrete_log", sys.modules[__name__])


quadratic_congruence = _r._native_function(
    "quadratic_congruence", sys.modules[__name__]
)


def _valid_expr(expr):
    """The integer coefficients of the univariate polynomial ``expr``."""
    from sympy_bela.polys import ZZ, Poly

    if not expr.is_polynomial():
        raise ValueError("The expression should be a polynomial")
    polynomial = Poly(expr)
    if not polynomial.is_univariate:
        raise ValueError("The expression should be univariate")
    if not polynomial.domain == ZZ:
        raise ValueError("The expression should should have integer coefficients")
    return polynomial.all_coeffs()


polynomial_congruence = _r._native_function(
    "polynomial_congruence", sys.modules[__name__]
)


binomial_mod = _r._native_function("binomial_mod", sys.modules[__name__])


def _binomial_mod_prime_power(n, m, p, q):
    """``binomial(n, m) % p**q`` for a prime ``p``."""
    return int(_r.nt_binomial_mod_prime_power(n, m, p, q))
