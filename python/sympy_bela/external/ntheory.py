"""Integer functions SymPy takes from gmpy2 or python-flint when installed
(``sympy.external.ntheory``), from the shared operation table."""

import math
import sys

import sympy_bela._sympy_bela as _r

_module = sys.modules[__name__]
bit_scan1 = _r._native_function("external_ntheory.bit_scan1", _module)
bit_scan0 = _r._native_function("external_ntheory.bit_scan0", _module)
remove = _r._native_function("external_ntheory.remove", _module)
factorial = _r._native_function("external_ntheory.factorial", _module)
sqrt = _r._native_function("external_ntheory.sqrt", _module)
sqrtrem = _r._native_function("external_ntheory.sqrtrem", _module)
gcdext = _r._native_function("external_ntheory.gcdext", _module)
is_square = _r._native_function("external_ntheory.is_square", _module)
invert = _r._native_function("external_ntheory.invert", _module)
legendre = _r._native_function("external_ntheory.legendre", _module)
jacobi = _r._native_function("external_ntheory.jacobi", _module)
kronecker = _r._native_function("external_ntheory.kronecker", _module)
iroot = _r._native_function("external_ntheory.iroot", _module)
is_fermat_prp = _r._native_function("external_ntheory.is_fermat_prp", _module)
is_euler_prp = _r._native_function("external_ntheory.is_euler_prp", _module)
is_strong_prp = _r._native_function("external_ntheory.is_strong_prp", _module)
is_fibonacci_prp = _r._native_function("external_ntheory.is_fibonacci_prp", _module)
is_lucas_prp = _r._native_function("external_ntheory.is_lucas_prp", _module)
is_strong_lucas_prp = _r._native_function(
    "external_ntheory.is_strong_lucas_prp", _module
)
is_selfridge_prp = _r._native_function("external_ntheory.is_selfridge_prp", _module)
is_strong_selfridge_prp = _r._native_function(
    "external_ntheory.is_strong_selfridge_prp", _module
)
is_bpsw_prp = _r._native_function("external_ntheory.is_bpsw_prp", _module)
is_strong_bpsw_prp = _r._native_function("external_ntheory.is_strong_bpsw_prp", _module)
del _module

gcd = math.gcd
lcm = math.lcm
