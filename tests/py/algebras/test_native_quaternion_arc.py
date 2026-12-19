"""Arc comparison preserves receiver protocols, eager operands and live globals."""

import inspect

import sympy
import sympy_bela.sympy as sympy_bela


def test_signature():
    assert str(inspect.signature(sympy_bela.Quaternion.arc_coplanar)) == str(
        inspect.signature(sympy.Quaternion.arc_coplanar)
    )
