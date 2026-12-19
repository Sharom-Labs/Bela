"""Dirac gamma matrices in tensor notation; the algorithms (Kahane's
simplification, traces) are native Rust."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.tensor.tensor import TensorHead, TensorIndexType, TensorSymmetry

LorentzIndex = TensorIndexType("LorentzIndex", dim=4, dummy_name="L")

GammaMatrix = TensorHead(
    "GammaMatrix", [LorentzIndex], TensorSymmetry.no_symmetry(1), comm=None
)


def _hep(name, *args):
    return _r._native_function("_slim_ph1_hep", _sys.modules[__name__])(name, (*args, GammaMatrix, LorentzIndex))


import sys as _sys

extract_type_tens = _r._native_function("extract_type_tens", _sys.modules[__name__])
simplify_gamma_expression = _r._native_function(
    "simplify_gamma_expression", _sys.modules[__name__]
)
simplify_gpgp = _r._native_function("simplify_gpgp", _sys.modules[__name__])
gamma_trace = _r._native_function("gamma_trace", _sys.modules[__name__])
kahane_simplify = _r._native_function("kahane_simplify", _sys.modules[__name__])


def _simplify_single_line(expression):
    return _hep("_simplify_single_line", expression)
