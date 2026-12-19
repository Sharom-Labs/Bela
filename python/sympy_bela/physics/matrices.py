"""Known physical matrices; computations are native Rust."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.matrices.dense import diag as _diag

minkowski_tensor = _diag(1, -1, -1, -1)


import sys as _sys

msigma = _r._native_function("msigma", _sys.modules[__name__])
mgamma = _r._native_function("mgamma", _sys.modules[__name__])
pat_matrix = _r._native_function("pat_matrix", _sys.modules[__name__])


mdft = _r._native_function("mdft", _sys.modules[__name__])
