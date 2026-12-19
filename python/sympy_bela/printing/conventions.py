"""Conventions common to the printers (computed in Rust).

>>> from sympy_bela.printing.conventions import split_super_sub
>>> split_super_sub('a_x^1')
('a', ['1'], ['x'])
>>> split_super_sub('var_sub1__sup_sub2')
('var', ['sup'], ['sub1', 'sub2'])
"""

import sys as _sys
import sympy_bela._sympy_bela as _r
__all__ = ["requires_partial", "split_super_sub"]
split_super_sub = _r._native_function("split_super_sub", _sys.modules[__name__])
requires_partial = _r._native_function("requires_partial", _sys.modules[__name__])
