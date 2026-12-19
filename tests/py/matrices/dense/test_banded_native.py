"""`banded` with function bands (the host's callables), compared with live
SymPy; a band whose function returns zero at its start keeps SymPy's
placeholder `Dummy` there."""

import re

import pytest
import sympy as sp
import sympy_bela.sympy as sr

CASES = [
    "banded(4, {0: lambda i: i + 1, 1: lambda i: 0})",
    "banded(3, {0: lambda i: i})",
    "banded(3, 4, {-1: lambda i: x**i})",
    "banded({0: lambda i: 2, 1: (1, 2)})",
    "banded(3, {0: lambda i: 1, 1: lambda i: 1 / 0})",
    "banded(2, {0: lambda i: i + 1, 1: (5,)}, rows=3)",
]


def run(lib, src):
    ns = dict(vars(lib))
    ns["x"] = lib.Symbol("x")
    try:
        r = eval(src, ns)
        # The dummy's number (and so the column padding) varies.
        text = re.sub(r"_Dummy_\d+", "_Dummy", repr(r))
        return f"{type(r).__name__} " + re.sub(r" +", " ", text)
    except Exception as e:  # noqa: BLE001 - compared
        return f"{type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_function_bands(src):
    assert run(sr, src) == run(sp, src)
