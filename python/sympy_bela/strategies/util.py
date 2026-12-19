"""Tree access shared by the traversals (``sympy.strategies.util``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.strategies.util import *

assoc = _r._native_function("strategies.assoc", _sys.modules[__name__])
