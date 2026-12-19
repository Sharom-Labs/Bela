"""SymPy's ``sympy.polys.polytools``: ``Poly`` and the polynomial
functions (most defined in ``sympy_bela.polys``), and the functions under SymPy's
options that call into Rust (``sympy_bela._sympy_bela.polys.polytools``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.polys.polytools import nth_power_roots_poly, sqf_norm
from sympy_bela.core import sympify
from sympy_bela.polys import (
    LC,
    LM,
    LT,
    GroebnerBasis,
    Poly,
    PurePoly,
    all_roots,
    cancel,
    cofactors,
    compose,
    content,
    count_roots,
    decompose,
    degree,
    degree_list,
    discriminant,
    div,
    exquo,
    factor,
    factor_list,
    gcd,
    gcd_list,
    gcdex,
    gff_list,
    groebner,
    ground_roots,
    half_gcdex,
    intervals,
    invert,
    is_zero_dimensional,
    lcm,
    lcm_list,
    monic,
    nroots,
    parallel_poly_from_expr,
    pdiv,
    pexquo,
    poly,
    pquo,
    prem,
    primitive,
    quo,
    real_roots,
    reduced,
    refine_root,
    rem,
    resultant,
    sqf,
    sqf_list,
    sqf_part,
    sturm,
    subresultants,
    terms_gcd,
    total_degree,
    trunc,
)

__all__ = [
    "LC",
    "LM",
    "LT",
    "GroebnerBasis",
    "Poly",
    "PurePoly",
    "all_roots",
    "cancel",
    "cofactors",
    "compose",
    "content",
    "count_roots",
    "decompose",
    "degree",
    "degree_list",
    "discriminant",
    "div",
    "exquo",
    "factor",
    "factor_list",
    "gcd",
    "gcd_list",
    "gcdex",
    "gff",
    "gff_list",
    "groebner",
    "ground_roots",
    "half_gcdex",
    "intervals",
    "invert",
    "is_zero_dimensional",
    "lcm",
    "lcm_list",
    "monic",
    "nroots",
    "nth_power_roots_poly",
    "parallel_poly_from_expr",
    "pdiv",
    "pexquo",
    "poly",
    "poly_from_expr",
    "pquo",
    "prem",
    "primitive",
    "quo",
    "real_roots",
    "reduced",
    "refine_root",
    "rem",
    "resultant",
    "sqf",
    "sqf_list",
    "sqf_norm",
    "sqf_part",
    "sturm",
    "subresultants",
    "terms_gcd",
    "total_degree",
    "trunc",
]

_pt = _r.polys.polytools
gff = _pt.gff
poly_from_expr = _pt.poly_from_expr


def _poly_from_expr(name, f, gens, args, flags=()):
    """``poly_from_expr(f, *gens, **args)``: the poly and ``opt.polys``;
    ``ComputationFailed`` without generators."""
    from sympy_bela.polys import ComputationFailed, Poly

    polys = args.get("polys")
    if isinstance(f, Poly):
        rest = {k: v for k, v in args.items() if k != "polys"}
        return Poly(f, *gens, **rest), polys is not False
    rep = _pt._poly_from_expr_args(sympify(f), gens, args, list(flags))
    if rep is None:
        raise ComputationFailed(name, 1, [f])
    return Poly._new(rep), bool(polys)


def _out(result, polys):
    return result if polys else result.as_expr()


def to_rational_coeffs(f):
    """``(lc, alpha, None, g)`` with ``f(x) = lc*alpha**n*g(x/alpha)``, or
    ``(None, None, beta, g)`` with ``f(x) = g(x - beta)``, making the
    square roots in the coefficients rational; ``None`` when neither
    does."""
    from sympy_bela.polys import Poly

    r = _pt._poly_to_rational_coeffs(f._rep)
    if r is None:
        return None
    return (*r[:3], Poly._new(r[3]))


def _torational_factor_list(p, x):
    """The factors of ``p`` from those of its polynomial with rational
    coefficients (``to_rational_coeffs``), or ``None``."""
    return _pt._torational_factor_list(sympify(p), sympify(x))


from sympy_bela.polys.monomials import Monomial  # noqa: F401 - live source constructor
