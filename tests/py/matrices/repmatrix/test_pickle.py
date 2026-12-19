"""Matrix domain integers serialize as primitive data, at every protocol."""

import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
@pytest.mark.parametrize("values", [[[1, 2], [3, 4]], [[2**150, -(2**170)]], [[]]])
def test_integer_matrix_storage_pickle(values, protocol):
    def run(module):
        matrix = module.Matrix(values)
        restored = pickle.loads(pickle.dumps(matrix, protocol))
        return str(restored), restored.shape, restored == matrix

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
@pytest.mark.parametrize(
    "kind", ["rational", "float", "imaginary", "symbol", "algebraic"]
)
def test_domain_pickle_success_and_failures_match(kind, protocol):
    def run(module):
        value = {
            "rational": lambda: module.Rational(1, 2),
            "float": lambda: module.Float("0.1", 70),
            "imaginary": lambda: module.I,
            "symbol": lambda: module.Symbol("x"),
            "algebraic": lambda: module.sqrt(2),
        }[kind]()
        matrix = module.Matrix([[value]])
        try:
            restored = pickle.loads(pickle.dumps(matrix, protocol))
        except Exception as error:  # noqa: BLE001 - compare the live oracle's exception
            return type(error).__name__, str(error)
        return "ok", str(restored), restored == matrix

    assert run(sympy_bela) == run(sympy)
