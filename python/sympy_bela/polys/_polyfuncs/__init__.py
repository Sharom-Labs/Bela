"""More function-level ``sympy.polys.polytools`` (the table operations of
``sympy_bela._sympy_bela.polys.polytools``, and ``poly`` and
``parallel_poly_from_expr``)."""

from sympy_bela._sympy_bela.polys import polytools as _core
from sympy_bela._sympy_bela.polys.polytools import (
    cancel,
    cofactors,
    decompose,
    factor,
    factor_list,
    gcd,
    gcd_list,
    gff_list,
    ground_roots,
    lcm,
    lcm_list,
    poly,
    sqf,
    sqf_list,
    sturm,
    subresultants,
    trunc,
)

__all__ = [
    "cancel",
    "cofactors",
    "decompose",
    "factor",
    "factor_list",
    "gcd",
    "gcd_list",
    "gff_list",
    "ground_roots",
    "lcm",
    "lcm_list",
    "parallel_poly_from_expr",
    "poly",
    "sqf",
    "sqf_list",
    "sturm",
    "subresultants",
    "trunc",
]


def parallel_poly_from_expr(exprs, *gens, **args):
    """Construct polynomials from expressions."""
    from sympy_bela.polys.polyoptions import build_options

    return _core._parallel_poly_from_expr(exprs, build_options(gens, args))
