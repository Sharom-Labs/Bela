"""Single-letter and Greek-letter Symbols, as ``sympy.abc``.

``from sympy_bela.abc import x, y, alpha`` gives plain Symbols. ``_clash1``,
``_clash2`` and ``_clash`` map the names that clash with SymPy's namespace
(``E``, ``I``, ``N``, ``O``, ``Q``, ``S``, and ``beta``, ``gamma``, ``pi``,
``zeta``) to ``null``: as the ``locals`` of ``sympify`` they make those
names parse as Symbols (or Functions when called).
"""

from __future__ import annotations

from typing import Any

from sympy_bela.core import symbols
from sympy_bela.parsing.sympy_parser import null

a, b, c, d, e, f, g, h, i, j = symbols("a, b, c, d, e, f, g, h, i, j")
k, l, m, n, o, p, q, r, s, t = symbols("k, l, m, n, o, p, q, r, s, t")
u, v, w, x, y, z = symbols("u, v, w, x, y, z")

A, B, C, D, E, F, G, H, I, J = symbols("A, B, C, D, E, F, G, H, I, J")
K, L, M, N, O, P, Q, R, S, T = symbols("K, L, M, N, O, P, Q, R, S, T")
U, V, W, X, Y, Z = symbols("U, V, W, X, Y, Z")

alpha, beta, gamma, delta = symbols("alpha, beta, gamma, delta")
epsilon, zeta, eta, theta = symbols("epsilon, zeta, eta, theta")
iota, kappa, lamda, mu = symbols("iota, kappa, lamda, mu")
nu, xi, omicron, pi = symbols("nu, xi, omicron, pi")
rho, sigma, tau, upsilon = symbols("rho, sigma, tau, upsilon")
phi, chi, psi, omega = symbols("phi, chi, psi, omega")

# The names SymPy's own namespace defines (as SymPy computes them).
_clash1: dict[str, Any] = dict.fromkeys(("E", "I", "N", "O", "Q", "S"), null)
_clash2: dict[str, Any] = dict.fromkeys(("beta", "gamma", "pi", "zeta"), null)
_clash: dict[str, Any] = {**_clash1, **_clash2}
