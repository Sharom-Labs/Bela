"""Domain of rational reduction over inferred polynomial generators."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.polys.polyerrors import PolynomialError


def test_ratsimp_rejects_piecewise_generators():
    x, y = s.symbols("x y")
    piece = s.Piecewise((x, x > 0), (y, True))
    with pytest.raises(PolynomialError, match="Piecewise generators do not make sense"):
        s.ratsimp(piece)
    # A function of the piecewise expression is a different, opaque generator.
    opaque = s.sin(piece)
    assert s.ratsimp(opaque) == opaque
