"""``core.evalf.chop_parts`` and ``finalize_complex`` on raw mpf tuples
(identity, data and arbitrary-size accuracy metadata) against SymPy."""

import importlib
import itertools

import pytest

se = importlib.import_module("sympy.core.evalf")
re = importlib.import_module("sympy_bela.sympy.core.evalf")
PARTS = [
    None,
    (0, 0, 0, 0),
    (0, 1, 0, 1),
    (0, 1, -100, 1),
    (1, 3, -3, 2),
    ([0], 1, -100, 1),
    (0, 0, -456, -2),
    (0, 0, -123, -1),
]


@pytest.mark.parametrize("real,imag", list(itertools.product(PARTS, repeat=2)))
@pytest.mark.parametrize("accuracy", [0, 53, float("inf")])
def test_chop(real, imag, accuracy):
    value = (real, imag, accuracy, accuracy)
    assert re.chop_parts(value, 53) == se.chop_parts(value, 53)


@pytest.mark.parametrize("real,imag", list(itertools.product(PARTS[1:], repeat=2)))
@pytest.mark.parametrize("prec", [10, 53, 10**30, 1.5])
def test_finalize(real, imag, prec):
    if real == imag == (0, 0, 0, 0):
        with pytest.raises(ValueError, match="got complex zero with unknown accuracy"):
            re.finalize_complex(real, imag, prec)
    else:
        assert re.finalize_complex(real, imag, prec) == se.finalize_complex(
            real, imag, prec
        )


def test_chop_no_parts_is_lazy():
    assert re.chop_parts((None, None, 1, 2), None) == (None, None, 1, 2)


def test_zoo_passthrough():
    import sympy_bela.sympy as s

    assert re.chop_parts(s.zoo, None) is s.zoo
