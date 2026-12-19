"""Union-type expansion, topological sort and grouping."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.multipledispatch.utils import *

expand_tuples = _r._native_function("expand_tuples", _sys.modules[__name__])
reverse_dict = _r._native_function("reverse_dict", _sys.modules[__name__])
groupby = _r._native_function("groupby", _sys.modules[__name__])
