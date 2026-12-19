"""SymPy's ``sympy.ntheory.qs``: the self-initializing quadratic sieve (in
Rust, with SymPy's random polynomial choice)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["qs", "qs_factor"]

SievePolynomial = _r.SievePolynomial
FactorBaseElem = _r.FactorBaseElem
_generate_factor_base = _r._generate_factor_base
_generate_polynomial = _r._generate_polynomial
_gen_sieve_array = _r._gen_sieve_array
_check_smoothness = _r._check_smoothness
_trial_division_stage = _r._trial_division_stage


def _find_factor(N, smooth_relations, col):
    """The proper factors of ``N`` from the dependencies among the
    relations ``(u, v, parity vector)``, as a generator."""
    rels = [(int(u), int(v), int(vec)) for u, v, vec in smooth_relations]
    for g in _r.nt_qs_find_factor(int(N), rels, int(col)):
        yield int(g)


qs = _r._native_function("qs", sys.modules[__name__])


qs_factor = _r._native_function("qs_factor", sys.modules[__name__])
