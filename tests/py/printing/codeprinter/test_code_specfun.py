"""The code printers on special functions and arrays against SymPy's: the
same code, or the same exception."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _cases(M):
    x, y, z, n, a = M.symbols("x y z n a")
    A = import_module(M.__name__ + ".tensor.array")
    return {
        "Si": M.Si(x),
        "Ci": M.Ci(x),
        "Ei": M.Ei(x),
        "lowergamma": M.lowergamma(a, x),
        "uppergamma": M.uppergamma(a, x),
        "fresnels": M.fresnels(x),
        "fresnelc": M.fresnelc(x),
        "airyai": M.airyai(x),
        "airybi": M.airybi(x),
        "airyaiprime": M.airyaiprime(x),
        "airybiprime": M.airybiprime(x),
        "sinc": M.sinc(x),
        "hankel1": M.hankel1(n, x),
        "hankel2": M.hankel2(n, x),
        "jn": M.jn(n, x),
        "yn": M.yn(n, x),
        "expint1": M.expint(1, x),
        "expint2": M.expint(2, x),
        "betainc": M.betainc(a, x, y, z),
        "betainc_regularized": M.betainc_regularized(a, x, y, z),
        "polygamma": M.polygamma(n, x),
        "harmonic": M.harmonic(n),
        "harmonic2": M.harmonic(n, 2),
        "bernoulli": M.bernoulli(n),
        "array1": M.Array([1, 2]),
        "array2": M.Array([[1, 2], [3, 5]]),
        "array3": M.Array([[[1, x, 3]]]),
        "array-empty": M.Array([], (0,)),
        "array-empty2": M.Array([], (0, 0)),
        "sparse-array": A.ImmutableSparseNDimArray([[0, 2], [x, 0]]),
    }


def _printer(M, name):
    numpy = lambda: import_module(M.__name__ + ".printing.numpy")
    pycode = lambda: import_module(M.__name__ + ".printing.pycode")
    return {
        "scipy": lambda e: numpy().SciPyPrinter().doprint(e),
        "numpy": lambda e: numpy().NumPyPrinter().doprint(e),
        "jax": lambda e: numpy().JaxPrinter().doprint(e),
        "mpmath": lambda e: pycode().MpmathPrinter().doprint(e),
        "python": lambda e: pycode().pycode(e),
        "octave": M.octave_code,
        "julia": M.julia_code,
        "mathematica": M.mathematica_code,
        "c": M.ccode,
    }[name]


def _run(M, printer, case):
    try:
        return _printer(M, printer)(_cases(M)[case])
    except Exception as ex:  # noqa: BLE001 - compared with SymPy's
        return type(ex).__name__


PRINTERS = [
    "scipy",
    "numpy",
    "jax",
    "mpmath",
    "python",
    "octave",
    "julia",
    "mathematica",
    "c",
]


@pytest.mark.parametrize("case", sorted(_cases(sympy)))
@pytest.mark.parametrize("printer", PRINTERS)
def test_same_code(printer, case):
    if printer == "mathematica" and case == "array-empty2":
        pytest.skip("SymPy's NDimArray.tolist() divides by zero on shape (0, 0)")
    assert _run(sympy_bela, printer, case) == _run(sympy, printer, case)
