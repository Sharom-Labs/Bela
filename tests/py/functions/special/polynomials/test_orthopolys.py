"""Orthogonal polynomials against SymPy: the generators of
sympy/polys/orthopolys.py (``jacobi_poly``, ..., ``spherical_bessel_fn``)
and the function classes of sympy/functions/special/polynomials.py."""

import json
import re
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public

SHARED_ADOPTIONS = load_adoptions("shared_kernel_alias_adoptions.json")

# These stored SymPy values truncate a noninteger order or fail to construct
# it.
# Independent continuation values are checked in test_orthopoly_evalf.py.
NONINTEGER_DEGREE_ADOPTIONS = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("noninteger_degree_adoptions.json")
    .read_text()
)

N = range(11)

CASES = []

# -- the generators, n = 0..10 -----------------------------------------------------
for n in N:
    CASES += [
        f"jacobi_poly({n}, a, b, x)",
        f"jacobi_poly({n}, 1, 2, x)",
        f"gegenbauer_poly({n}, a, x)",
        f"gegenbauer_poly({n}, Rational(3, 2), x)",
        f"chebyshevt_poly({n}, x)",
        f"chebyshevu_poly({n}, x)",
        f"hermite_poly({n}, x)",
        f"hermite_prob_poly({n}, x)",
        f"legendre_poly({n}, x)",
        f"laguerre_poly({n}, x)",
        f"laguerre_poly({n}, x, a)",
        f"spherical_bessel_fn({n}, x)",
        f"spherical_bessel_fn({-n}, x)",
    ]
CASES += [
    "chebyshevt_poly(64, x)",
    "chebyshevt_poly(75, x)",
    "chebyshevt_poly(100, x)",
    "chebyshevt_poly(75, x) == (2*chebyshevt_poly(37, x)*chebyshevt_poly(38, x) - x).expand()",
    "chebyshevu_poly(30, x)",
    "legendre_poly(25, x)",
    "hermite_poly(20, y)",
    # polys=True and a missing generator
    "jacobi_poly(1, a, b, x, polys=True)",
    "jacobi_poly(2, a, b, polys=True)",
    "gegenbauer_poly(1, a, x, polys=True)",
    "gegenbauer_poly(3, 2, x, polys=True)",
    "chebyshevt_poly(1, x, polys=True)",
    "chebyshevt_poly(4, polys=True)",
    "chebyshevu_poly(3, polys=True)",
    "hermite_poly(3, x, polys=True)",
    "hermite_prob_poly(3, polys=True)",
    "legendre_poly(3, x, polys=True)",
    "legendre_poly(3, polys=True)",
    "laguerre_poly(2, x, a, polys=True)",
    "laguerre_poly(2, polys=True)",
    "spherical_bessel_fn(3, x, polys=True)",
    "spherical_bessel_fn(-3, x, polys=True)",
    "spherical_bessel_fn(2)",
    # other generators and parameters
    "chebyshevt_poly(3, x + 1)",
    "chebyshevt_poly(3, 2)",
    "chebyshevt_poly(3, Rational(1, 2))",
    "chebyshevt_poly(3, 0.5)",
    "chebyshevt_poly(3, sin(x))",
    "legendre_poly(4, 2*y)",
    "hermite_poly(3, I)",
    "jacobi_poly(2, a, b, 3)",
    "jacobi_poly(2, 1, 2, y + 1)",
    "jacobi_poly(2, -1, -1, x)",
    "jacobi_poly(1, -1, -1, x)",
    "jacobi_poly(1, 0.5, 2, x)",
    "jacobi_poly(3, Rational(1, 3), Rational(-2, 5), x)",
    "jacobi_poly(2, a, 1, x)",
    "jacobi_poly(2, a*b, a + b, x)",
    "gegenbauer_poly(2, 0, x)",
    "gegenbauer_poly(3, 2.5, x)",
    "gegenbauer_poly(2, I, x)",
    "gegenbauer_poly(2, a**2, x)",
    "laguerre_poly(2, x, 1.5)",
    "laguerre_poly(3, x, Rational(1, 2))",
    "laguerre_poly(3, x, -1)",
    "laguerre_poly(Rational(5, 2), x)",
    "laguerre_poly(2.7, x)",
    "jacobi_poly(Rational(7, 3), a, b, x)",
    # errors
    "jacobi_poly(-1, a, b, x)",
    "gegenbauer_poly(-1, a, x)",
    "chebyshevt_poly(-1, x)",
    "chebyshevu_poly(-1, x)",
    "hermite_poly(-1, x)",
    "hermite_prob_poly(-1, x)",
    "legendre_poly(-1, x)",
    "laguerre_poly(-1, x)",
    "chebyshevt_poly(-2.5, x)",
    "chebyshevt_poly(n, x)",
    "chebyshevt_poly(nan, x)",
    "chebyshevt_poly(I, x)",
    "chebyshevt_poly(oo, x)",
    "spherical_bessel_fn(n, x)",
]

# -- the functions at n = 0..10 ----------------------------------------------------
for n in N:
    CASES += [
        f"jacobi({n}, a, b, x)",
        f"jacobi({n}, 2, 3, x)",
        f"gegenbauer({n}, a, x)",
        f"gegenbauer({n}, Rational(1, 3), x)",
        f"chebyshevt({n}, x)",
        f"chebyshevt({-n}, x)",
        f"chebyshevu({n}, x)",
        f"chebyshevu({-n}, x)",
        f"legendre({n}, x)",
        f"legendre({-n}, x)",
        f"hermite({n}, x)",
        f"hermite_prob({n}, x)",
        f"laguerre({n}, x)",
        f"laguerre({-n}, x)",
        f"assoc_laguerre({n}, alpha, x)",
        f"assoc_laguerre({n}, 2, x)",
    ]
    for m in range(-n, n + 1):
        CASES.append(f"assoc_legendre({n}, {m}, x)")

CASES += [
    # values at numbers
    "legendre(10, -1)",
    "legendre(11, -1)",
    "legendre(10, 1)",
    "legendre(10, 0)",
    "legendre(11, 0)",
    "legendre(3, 0.5)",
    "legendre(4, Rational(1, 3))",
    "chebyshevt(2, I)",
    "chebyshevt(5, sqrt(2))",
    "hermite(4, 2)",
    "laguerre(3, 1.5)",
    "jacobi(2, 1, 2, 0.5)",
    "assoc_legendre(3, 2, 0)",
    "assoc_legendre(2, 1, Rational(1, 2))",
    "assoc_legendre(3, 1, x + 1)",
    "chebyshevt(3, x + 1)",
    "chebyshevu(3, x**2)",
    "legendre(5 - k, x).subs(k, 2)",
    "laguerre(-2, x)",
    "laguerre(-3, x)",
    "chebyshevt(n, 1.0)",
    "chebyshevt(n, 0.0)",
    # roots
    "chebyshevt_root(1, 0)",
    "chebyshevt_root(3, 1)",
    "chebyshevt_root(4, 2)",
    "chebyshevt_root(5, 4)",
    "chebyshevu_root(3, 2)",
    "chebyshevu_root(4, 0)",
    "chebyshevu_root(5, 3)",
    "chebyshevt_root(3.5, 0.5)",
    "chebyshevt_root(3, 3)",
    "chebyshevt_root(3, -1)",
    "chebyshevu_root(2, 2)",
    "chebyshevt_root(3, I)",
    "chebyshevt_root(3, z)",
    "chebyshevt_root(z, 1)",
    "chebyshevt_root(mp, 0)",
    "chebyshevt_root(3, 1, evaluate=False)",
    "[chebyshevt(n_, chebyshevt_root(n_, k_)) for n_ in range(1, 4) for k_ in range(n_)]",
    "[chebyshevu(n_, chebyshevu_root(n_, k_)) for n_ in range(1, 4) for k_ in range(n_)]",
    # jacobi
    "jacobi(n, a, b, x)",
    "jacobi(n, a, a, x)",
    "jacobi(n, a, -a, x)",
    "jacobi(n, -b, b, x)",
    "jacobi(n, 0, 0, x)",
    "jacobi(n, S.Half, S.Half, x)",
    "jacobi(n, Rational(-1, 2), Rational(-1, 2), x)",
    "jacobi(2, a, a, x)",
    "jacobi(3, Rational(-1, 2), Rational(-1, 2), x)",
    "jacobi(n, a, b, -x)",
    "jacobi(n, a, b, 1)",
    "jacobi(n, a, b, 0)",
    "jacobi(mp, a, b, oo)",
    "jacobi(n, a, b, oo)",
    "jacobi(mpi, 1, 2, oo)",
    "jacobi(-2.1, a, b, x)",
    "jacobi(-1, a, b, x)",
    "jacobi(2.0, a, b, x)",
    "jacobi(Rational(5, 2), a, b, x)",
    "jacobi(oo, a, b, x)",
    "jacobi(-oo, a, b, x)",
    "jacobi(nan, a, b, x)",
    "jacobi(zoo, a, b, x)",
    "jacobi(n, -0.5, 0.5, x)",
    "jacobi(n, 0.5, S.Half, x)",
    "jacobi_normalized(n, a, b, x)",
    "jacobi_normalized(2, 1, 1, x)",
    "jacobi_normalized(1, a, b, x)",
    # gegenbauer
    "gegenbauer(n, a, x)",
    "gegenbauer(-1, a, x)",
    "gegenbauer(-2.5, a, x)",
    "gegenbauer(2.5, a, x)",
    "gegenbauer(n, S.Half, x)",
    "gegenbauer(n, 1, x)",
    "gegenbauer(n, -1, x)",
    "gegenbauer(n, 0.5, x)",
    "gegenbauer(n, a, -x)",
    "gegenbauer(n, a, 0)",
    "gegenbauer(n, a, 1)",
    "gegenbauer(n, Rational(3, 4), -1)",
    "gegenbauer(n, Rational(1, 4), -1)",
    "gegenbauer(n, a, -1)",
    "gegenbauer(n, 2, -1)",
    "gegenbauer(mp, a, oo)",
    "gegenbauer(n, a, oo)",
    "gegenbauer(oo, a, x)",
    "gegenbauer(nan, a, x)",
    "gegenbauer(zoo, a, x)",
    # chebyshev
    "chebyshevt(n, x)",
    "chebyshevt(n, -x)",
    "chebyshevt(-n, x)",
    "chebyshevt(-n, -x)",
    "chebyshevt(n, 0)",
    "chebyshevt(n, 1)",
    "chebyshevt(n, oo)",
    "chebyshevt(n, -1)",
    "chebyshevt(2.0, x)",
    "chebyshevt(2.5, x)",
    "chebyshevt(oo, x)",
    "chebyshevt(nan, x)",
    "chebyshevt(I, x)",
    "chebyshevu(n, x)",
    "chebyshevu(n, -x)",
    "chebyshevu(-n, x)",
    "chebyshevu(-n + y, x)",
    "chebyshevu(-n - 2, x)",
    "chebyshevu(n, 0)",
    "chebyshevu(n, 1)",
    "chebyshevu(n, oo)",
    "chebyshevu(-1, x)",
    "chebyshevu(Rational(-5, 2), x)",
    "chebyshevu(-oo, x)",
    # legendre
    "legendre(n, x)",
    "legendre(n, 0)",
    "legendre(n, 1)",
    "legendre(n, oo)",
    "legendre(-n, x)",
    "legendre(n, -x)",
    "legendre(-n + k, x)",
    "legendre(-n - 1, x)",
    "legendre(-oo, x)",
    "legendre(oo, x)",
    "legendre(-3.0, x)",
    # assoc_legendre
    "assoc_legendre(n, m, x)",
    "assoc_legendre(n, 0, x)",
    "assoc_legendre(n, m, 0)",
    "assoc_legendre(n, -m, x)",
    "assoc_legendre(n, -2, x)",
    "assoc_legendre(0, 1, x)",
    "assoc_legendre(-1, 1, x)",
    "assoc_legendre(2, 3, x)",
    "assoc_legendre(2.5, 1, x)",
    "assoc_legendre(2, 1.0, x)",
    "assoc_legendre(n, 0.0, x)",
    "assoc_legendre(oo, 1, x)",
    # hermite
    "hermite(n, x)",
    "hermite(n, -x)",
    "hermite(-n, x)",
    "hermite(n, 0)",
    "hermite(n, oo)",
    "hermite(-1, x)",
    "hermite(2.5, x)",
    "hermite(-oo, x)",
    "hermite(n, I*x)",
    "hermite_prob(n, x)",
    "hermite_prob(n, -x)",
    "hermite_prob(-n, x)",
    "hermite_prob(n, 0)",
    "hermite_prob(n, oo)",
    "hermite_prob(-1, x)",
    # laguerre
    "laguerre(n, x)",
    "laguerre(n, 0)",
    "laguerre(n, oo)",
    "laguerre(n, -oo)",
    "laguerre(-n, x)",
    "laguerre(-n + k, x)",
    "laguerre(m, x)",
    "laguerre(-2.1, x)",
    "laguerre(Rational(5, 2), x)",
    "laguerre(oo, x)",
    "laguerre(nan, x)",
    "laguerre(ni, x)",
    # assoc_laguerre
    "assoc_laguerre(n, alpha, x)",
    "assoc_laguerre(n, m, x)",
    "assoc_laguerre(n, 0, x)",
    "assoc_laguerre(n, alpha, 0)",
    "assoc_laguerre(p, alpha, oo)",
    "assoc_laguerre(p, alpha, -oo)",
    "assoc_laguerre(n, alpha, oo)",
    "assoc_laguerre(-2.1, alpha, x)",
    "assoc_laguerre(-1, alpha, x)",
    "assoc_laguerre(2.5, a, x)",
    "assoc_laguerre(oo, a, x)",
    "assoc_laguerre(nan, a, x)",
    "[assoc_laguerre(i, 0, x).expand() == laguerre_poly(i, x) for i in range(10)]",
    # conjugates
    "conjugate(jacobi(mp, a, b, x))",
    "conjugate(gegenbauer(n, a, x))",
    "conjugate(chebyshevt(n, x))",
    "conjugate(chebyshevu(n, x))",
    "conjugate(legendre(n, x))",
    "conjugate(assoc_legendre(n, m, x))",
    "conjugate(hermite(n, x))",
    "conjugate(hermite_prob(n, x))",
    "conjugate(laguerre(n, x))",
    "conjugate(assoc_laguerre(n, alpha, x))",
    "conjugate(chebyshevt_root(3, 1, evaluate=False))",
    "conjugate(legendre(n, r))",
    # derivatives
    "diff(jacobi(n, a, b, x), x)",
    "diff(jacobi(n, a, b, x), n)",
    "diff(jacobi(n, a, b, x), a)",
    "diff(jacobi(n, a, b, x), b)",
    "diff(gegenbauer(n, a, x), x)",
    "diff(gegenbauer(n, a, x), n)",
    "diff(gegenbauer(n, a, x), a)",
    "diff(chebyshevt(n, x), x)",
    "diff(chebyshevt(n, x), n)",
    "diff(chebyshevu(n, x), x)",
    "diff(legendre(n, x), x)",
    "diff(legendre(n, x), n)",
    "diff(assoc_legendre(m, n, x), x)",
    "diff(assoc_legendre(n, m, x), m)",
    "diff(hermite(n, x), x)",
    "diff(hermite(n, x), n)",
    "diff(hermite_prob(n, x), x)",
    "diff(hermite_prob(n, x), n)",
    "diff(laguerre(n, x), x)",
    "diff(assoc_laguerre(n, alpha, x), x)",
    "diff(assoc_laguerre(n, alpha, x), alpha)",
    "diff(legendre(n, x**2), x)",
    "diff(chebyshevt(n, sin(x)), x, 2)",
    "diff(chebyshevt(5, x), x)",
    "diff(legendre(4, x), x)",
    "jacobi(n, a, b, x).fdiff(4)",
    "jacobi(n, a, b, x).fdiff(1)",
    "jacobi(n, a, b, x).fdiff(5)",
    "gegenbauer(n, a, x).fdiff(4)",
    "legendre(n, x).fdiff(1)",
    "legendre(n, x).fdiff(3)",
    "assoc_legendre(n, m, x).fdiff(1)",
    "assoc_legendre(n, m, x).fdiff(2)",
    "assoc_legendre(n, m, x).fdiff(4)",
    "chebyshevt(n, x).fdiff(1)",
    "chebyshevt(n, x).fdiff(3)",
    "chebyshevu(n, x).fdiff(1)",
    "hermite(n, x).fdiff(3)",
    "hermite_prob(n, x).fdiff(3)",
    "laguerre(n, x).fdiff(1)",
    "assoc_laguerre(n, alpha, x).fdiff(1)",
    "assoc_laguerre(n, alpha, x).fdiff(4)",
    # rewrites
    "hermite(n, x).rewrite(hermite_prob)",
    "hermite_prob(n, x).rewrite(hermite)",
    "hermite(3, x).rewrite(hermite_prob)",
    "(hermite(n, x) + hermite_prob(n, y)).rewrite(hermite)",
    "laguerre(n, x).rewrite(sin)",
    "chebyshevt(n, x).rewrite(cos)",
    # assumptions, structure and printing
    "chebyshevt(n, x).args",
    "chebyshevt(n, x).func",
    "chebyshevt(n, x).is_real",
    "legendre(n, r).is_real",
    "chebyshevt(n, x).is_commutative",
    "chebyshevt(n, x).free_symbols",
    "jacobi(n, a, b, x).subs(n, 2)",
    "legendre(n, x).subs(x, 0)",
    "hermite(n, x).subs(n, 3)",
    "laguerre(n, x).subs({n: 2, x: 3})",
    "chebyshevt(n, x) + chebyshevu(n, x)",
    "legendre(n, x)**2 * hermite(n, x)",
    "str(jacobi(n, a, b, x))",
    "str(assoc_laguerre(n, alpha, x) + chebyshevt_root(3, 1, evaluate=False))",
    "latex(jacobi(n, a, b, x))",
    "latex(gegenbauer(n, a, x))",
    "latex(chebyshevt(n, x)**2)",
    "latex(chebyshevu(n, x))",
    "latex(legendre(n, x))",
    "latex(assoc_legendre(n, m, x))",
    "latex(hermite(n, x))",
    "latex(laguerre(n, x))",
    "latex(assoc_laguerre(n, alpha, x))",
    "pycode(legendre(n, x))",
    "pycode(chebyshevt(n, x), allow_unknown_functions=True)",
    "SciPyPrinter().doprint(legendre(n, x))",
    "SciPyPrinter().doprint(jacobi(n, a, b, x))",
    "SciPyPrinter().doprint(assoc_laguerre(n, alpha, x))",
    "SciPyPrinter().doprint(assoc_legendre(n, m, x))",
    "SciPyPrinter().doprint(gegenbauer(n, a, x) + hermite(n, x) + laguerre(n, x))",
    "SciPyPrinter().doprint(chebyshevt(n, x)*chebyshevu(n, x))",
    "SymPyPrinter().doprint(chebyshevt(n, x))",
    "SymPyPrinter().doprint(assoc_legendre(n, m, x))",
    # numerical evaluation
    "legendre(n, x).evalf()",
    "legendre(n, x).evalf(subs={n: 2, x: 0.5})",
    "laguerre(n, x).evalf(subs={n: 2.5, x: 0.5})",
    "assoc_laguerre(2.5, 1.5, x)",
    "hermite_prob(2.5, 0.5)",
    "assoc_laguerre(n, 1.5, 0.5).evalf(subs={n: 2.5})",
    "jacobi(1.5, 0.5, 0.5, 0.5)",
    "gegenbauer(2.5, 1.0, 0.5)",
    "chebyshevt_root(3, 1).evalf()",
    "chebyshevt(3, 0.25).evalf(30)",
    "jacobi(n, a, b, x).evalf()",
]


# -- domains, reflections, roots, derivatives and printing ------------------------
CASES += [
    "jacobi(2, sqrt(2), 1, x)",
    "jacobi(3, sqrt(2), sqrt(3), x)",
    "gegenbauer(3, sqrt(3), x)",
    "gegenbauer(4, pi, x)",
    "laguerre_poly(3, x, pi)",
    "assoc_laguerre(3, sqrt(2), x)",
    "assoc_laguerre(3, 2.5, x)",
    "assoc_laguerre(3, I, x)",
    "jacobi(3, a, 2.5, x)",
    "jacobi(2, 0.25, 1.5, x)",
    "gegenbauer(2, a + 0.5, x)",
    "gegenbauer(3, 2.25, x)",
    "jacobi(2, I, a, x)",
    "jacobi(2, I, 2, x)",
    "gegenbauer(3, 1 + I, x)",
    "gegenbauer(3, a*I, x)",
    "jacobi(2, a, b**2, x)",
    "jacobi(3, a, 1/a, x)",
    "gegenbauer(3, 1/a, x)",
    "assoc_laguerre(2, a/b, x)",
    "jacobi(2, a, b, sqrt(2))",
    "jacobi(3, a, b, I*x)",
    "jacobi(2, a, b, x**2 + 1)",
    "gegenbauer(3, a, 2*x)",
    "gegenbauer(3, a, -x + 1)",
    "chebyshevt(3, -x + 1)",
    "chebyshevt(3, 1 - 2*x)",
    "legendre(4, -2*x)",
    "legendre(3, x - y)",
    "hermite(4, -x)",
    "hermite(3, x/2)",
    "laguerre(3, -x)",
    "laguerre(-3, -x)",
    "assoc_legendre(3, 2, -x)",
    "assoc_legendre(4, -2, 2*x)",
    "assoc_legendre(2, 2, 1)",
    "assoc_legendre(3, 1, sqrt(2))",
    "assoc_legendre(n, 2, x)",
    "assoc_legendre(2, m, x)",
    "assoc_legendre(3, 2, y + 1)",
    "jacobi(n, a, b, 2*x)",
    "jacobi(n, a, b, -2*x)",
    "jacobi(-n, a, b, x)",
    "jacobi(n, 1, 1, x)",
    "jacobi(n, 2, -2, x)",
    "jacobi(n, -2, 2, x)",
    "jacobi(n, S.Half, -S.Half, x)",
    "jacobi(3, 1, -1, x)",
    "jacobi(2, a, -a, x)",
    "jacobi(2, 0, 0, x)",
    "jacobi(2, S.Half, S.Half, x)",
    "gegenbauer(n, a, 2)",
    "gegenbauer(n, 0, x)",
    "gegenbauer(n, 2, x)",
    "gegenbauer(-n, a, x)",
    "gegenbauer(p, a, -1)",
    "gegenbauer(n, I, -1)",
    "gegenbauer(n, nan, -1)",
    "chebyshevt(n + 1, -x)",
    "chebyshevt(-n - 1, x)",
    "chebyshevu(-n - 1, x)",
    "chebyshevu(-n - 3, x)",
    "chebyshevu(1 - n, x)",
    "chebyshevu(-2, x)",
    "chebyshevu(-3, x)",
    "chebyshevu(-2.5, x)",
    "chebyshevu(-1.0, x)",
    "legendre(-n - 2, x)",
    "legendre(1 - n, x)",
    "legendre(n, 2)",
    "hermite(n, 1)",
    "hermite(n, -1)",
    "laguerre(-n - 1, x)",
    "laguerre(-n - 2, x)",
    "laguerre(1 - n, x)",
    "laguerre(n, 1)",
    "laguerre(2*n, x)",
    "laguerre(n + S.Half, x)",
    "assoc_laguerre(n, alpha, 1)",
    "assoc_laguerre(-n, alpha, oo)",
    "assoc_laguerre(n, alpha, -x)",
    "assoc_laguerre(mpi, alpha, oo)",
    "assoc_laguerre(2*mp, alpha, -oo)",
    "assoc_laguerre(I, alpha, oo)",
    "chebyshevt_root(n, k)",
    "chebyshevt_root(mpi, 0)",
    "chebyshevt_root(Rational(5, 2), 2)",
    "chebyshevu_root(Rational(5, 2), Rational(3, 2))",
    "chebyshevt_root(4, 1.5)",
    "chebyshevt_root(4.0, 2)",
    "chebyshevu_root(oo, 2)",
    "chebyshevt_root(nan, 1)",
    "chebyshevt(3, chebyshevt_root(3, 0))",
    "jacobi(n, a, b, x).diff(x, 2)",
    "gegenbauer(n, a, x).diff(x, 2)",
    "assoc_legendre(n, m, x).diff(x)",
    "assoc_laguerre(n, alpha, x).diff(x, 2)",
    "chebyshevu(n, x).diff(x)",
    "(legendre(n, x)*hermite(n, x)).diff(x)",
    "legendre(n, sin(x)).diff(x)",
    "conjugate(jacobi(n, I, b, x))",
    "conjugate(legendre(I, x))",
    "conjugate(chebyshevt(n, I))",
    "conjugate(assoc_legendre(n, I, I*x))",
    "jacobi(n, a, b, x).subs(x, -y)",
    "legendre(n, x).subs(n, -3)",
    "hermite(n, x).subs(n, -1)",
    "laguerre(n, x).subs(n, Rational(1, 2))",
    "chebyshevt(n, x).subs(n, 4)",
    "chebyshevt(n, x).subs(x, 0)",
    "chebyshevt(n, x).subs(x, -1)",
    "assoc_legendre(n, m, x).subs(m, -2)",
    "jacobi_normalized(0, 0, 0, x)",
    "jacobi_normalized(n, 1, 1, x)",
    "jacobi_normalized(2, a, b, x)",
    "jacobi_normalized(n, a, -a, x)",
    "expand(jacobi(3, 1, 2, x))",
    "factor(legendre(6, x))",
    "simplify(chebyshevt(n, x) - chebyshevt(n, x))",
    "roots(legendre(4, x), x)",
    "chebyshevt(n, x).as_real_imag()",
    "legendre(n, x).is_polynomial(x)",
    "hermite(3, x).is_polynomial(x)",
    "srepr(chebyshevt(n, x, evaluate=False))",
    "chebyshevt(5, x, evaluate=False)",
    "legendre(-1, x, evaluate=False).doit()",
    "jacobi(n, a, b, x).has(a)",
    "latex(hermite_prob(n, x))",
    "latex(chebyshevt_root(3, 1, evaluate=False))",
    "latex(jacobi(n, a, b, x)**2)",
    "pretty(chebyshevt(n, x))",
    "pycode(chebyshevt(n, x))",
    "pycode(chebyshevt_root(n, k, evaluate=False))",
    "SciPyPrinter().doprint(hermite_prob(n, x))",
    "SciPyPrinter().doprint(chebyshevt_root(n, k, evaluate=False))",
    "SciPyPrinter().doprint(chebyshevt(n, x)**2 + legendre(n, x))",
    # a Float degree is an integer only when it is zero
    "legendre(Float('-0.0', 5), x)",
    "hermite(Float('-0.0'), -1)",
    "laguerre(Float('-0.0'), 0)",
    "chebyshevt(Float(0.0), x)",
    "chebyshevu(Float(0.0), x)",
    "gegenbauer(Float(0.0), a, x)",
    "jacobi(Float(0.0), a, b, x)",
    "legendre(Float(2.0), x)",
]


def run(M, c):
    ns = public(M)
    if M is sympy:
        from sympy.polys.orthopolys import gegenbauer_poly, spherical_bessel_fn
        from sympy.printing.numpy import SciPyPrinter
        from sympy.printing.pycode import SymPyPrinter
    else:
        from sympy_bela.sympy.polys import gegenbauer_poly, spherical_bessel_fn
        from sympy_bela.sympy.printing.numpy import SciPyPrinter
        from sympy_bela.sympy.printing.pycode import SymPyPrinter
    ns.update(
        gegenbauer_poly=gegenbauer_poly,
        spherical_bessel_fn=spherical_bessel_fn,
        SciPyPrinter=SciPyPrinter,
        SymPyPrinter=SymPyPrinter,
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        n=M.Symbol("n"),
        k=M.Symbol("k"),
        alpha=M.Symbol("alpha"),
        r=M.Symbol("r", real=True),
        p=M.Symbol("p", positive=True),
        mp=M.Symbol("m", positive=True),
        mpi=M.Symbol("mpi", positive=True, integer=True),
        m=M.Symbol("m", negative=True),
        ni=M.Symbol("ni", noninteger=True),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, (list, tuple)):
        return repr([M.srepr(a) if hasattr(a, "args") else repr(a) for a in v])
    if isinstance(v, set):
        return repr(sorted(M.srepr(a) for a in v))
    if isinstance(v, (bool, type(None), str, type)):
        return v.__name__ if isinstance(v, type) else repr(v)
    return M.srepr(v) + " | " + str(v)


def normalize(s):
    """Dummies are numbered differently, and printers name their module."""
    s = re.sub(r"dummy_index=\d+", "dummy_index=?", s)
    return s.replace("'sympy.printing.", "'sympy_bela.printing.")


#: What needs mpmath's orthogonal polynomials raises NotImplementedError
#: in bela.
UNSUPPORTED = set()

#: Values through mpmath (any degree).
CASES += [
    "legendre(2.5, 0.5)",
    "chebyshevt(2.0, 0.5)",
    "jacobi(pi, 0.5, 0.25, 0.2).evalf()",
    "gegenbauer(pi, 2, 0.5).evalf()",
    "legendre(n, x).evalf(subs={n: 2.5, x: 0.5})",
]

#: The Sum rewrites.
CASES += [
    "assoc_legendre(n, m, x).rewrite('Sum')",
]


#: SymPy 1.14 raises TypeError for a negative noninteger chebyshevu order
#: (it negates None); U_(-n-2) = -U_n and U_(-1) = 0 (docs/known-differences/
#: constructors-give-wrong-values-at-exceptional-numbers.md).
_U_TYPE_ERROR = "ERR TypeError: bad operand type for unary -: 'NoneType'"
NEGATIVE_U_ORDERS = {
    "chebyshevu(Rational(-5, 2), x)": {
        "old": _U_TYPE_ERROR,
        "expected": "Mul(Integer(-1), chebyshevu(Rational(1, 2), Symbol('x'))) | -chebyshevu(1/2, x)",
    },
    "chebyshevu(-2.5, x)": {
        "old": _U_TYPE_ERROR,
        "expected": "Mul(Integer(-1), chebyshevu(Float('0.5', precision=53), Symbol('x'))) | -chebyshevu(0.5, x)",
    },
    "chebyshevu(-1.0, x)": {"old": _U_TYPE_ERROR, "expected": "Integer(0) | 0"},
}


@pytest.fixture(scope="module")
def polynomial_references(stored_reference_store, request):
    cases = [src for src in dict.fromkeys(CASES) if src not in UNSUPPORTED]
    answers = stored_reference_store.expected(
        "SymPy orthogonal polynomial generators and classes; normalized srepr and text or exception",
        {"expressions": cases},
        lambda: [normalize(run(sympy, src)) for src in cases],
        test=request.node.nodeid,
    )
    return dict(zip(cases, answers, strict=True))


@pytest.mark.parametrize("src", dict.fromkeys(CASES))
def test_same_as_sympy(src, polynomial_references):
    got = normalize(run(sympy_bela, src))
    if src == "gegenbauer(n, -1, x)":
        # At this parameter the generic zero value does not specialize at n=1.
        n, x = sympy_bela.symbols("n x")
        assert sympy_bela.gegenbauer(n, -1, x).subs(n, 1) == -2 * x
        return
    if src == "hermite_prob(n, 0)":
        n = sympy_bela.Symbol("n")
        assert sympy_bela.hermite_prob(n, 0).subs(n, 2) == -1
        return
    if src in UNSUPPORTED:
        assert got.startswith("ERR NotImplementedError")
        return
    expected = adopted_expected(SHARED_ADOPTIONS, src, polynomial_references[src])
    expected = adopted_expected(NEGATIVE_U_ORDERS, src, expected)
    expected = adopted_expected(NONINTEGER_DEGREE_ADOPTIONS, src, expected)
    # The stored reference predates the package rename; only its printer
    # module name moves. Preserve the exception type and the rest of its text.
    legacy = "'bela.printing."  # rename-bela: keep legacy key
    assert got == expected.replace(legacy, "'sympy_bela.printing.")


@pytest.mark.parametrize(
    "src",
    [
        "jacobi(-1, a, b, x, evaluate=False).rewrite('Sum')",
        "laguerre(ni, x, evaluate=False).rewrite('Sum')",
        "assoc_laguerre(-1, a, x, evaluate=False).rewrite('Sum')",
    ],
)
def test_sum_rewrite_errors(src):
    """The rewrites check their index before building the Sum."""
    assert run(sympy_bela, src) == run(sympy, src)


def test_chebyshevt_symbolic_order_reflection_preserves_fractional_specialization():
    n = sympy_bela.Symbol("n")
    arg = -sympy_bela.Rational(3, 2)
    result = sympy_bela.chebyshevt(n, arg)
    assert result == sympy_bela.chebyshevt(n, arg, evaluate=False)
    at_half = result.subs(n, sympy_bela.S.Half)
    assert at_half == sympy_bela.chebyshevt(sympy_bela.S.Half, arg)
    assert abs(complex(at_half.evalf()) - 0.5j) < 1e-14


def test_chebyshevt_integer_order_keeps_polynomial_parity():
    k = sympy_bela.Symbol("k", integer=True)
    x = sympy_bela.Symbol("x")
    assert sympy_bela.chebyshevt(k, -x) == (-1) ** k * sympy_bela.chebyshevt(k, x)
