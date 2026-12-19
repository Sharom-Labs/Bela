"""sympy.concrete.guess beyond SymPy's own tests: other generating
function types, string `types`, mixed term types, `all=True` and the
IndexError of an all-zero tail."""

import mpmath as mp
import pytest
import sympy
import sympy.concrete.guess
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.concrete.guess as _bela_sympy_concrete_guess  # noqa: F401 - load the submodule
from module_namespace import public

rg = sympy_bela.concrete.guess
sg = sympy.concrete.guess

CASES = [
    "ggf([k + 1 for k in range(12)], types=['ogf', 'lgf', 'hlgf'])",
    "ggf(sympify('[3/2, 11/2, 0, -121/2, -363/2, 121]'))",
    "ggf([factorial(k) for k in range(12)], types=['ogf', 'egf', 'lgf'])",
    "ggf([k + 1 for k in range(12)], types='ogf')",
    "ggf([0, 1, 1, 2, 3, 5, 8, 13])",
    "rationalize(Float('0.3333333333', 30))",
    "rationalize(Rational(7, 3))",
    "find_simple_recurrence_vector([Rational(1, 2), 1, 2, 4, 8, 16])",
    "find_simple_recurrence_vector([0, 0, 0])",
    "find_simple_recurrence([1, 2, 4, 8, 16, 32], A=Function('f'))",
    "guess([1, 2, 6, 24, 120], all=True)",
    "guess([1, 4, 9, 16, 25], variables=[Symbol('x')])",
    "guess_generating_function_rational([1, 1, 1, 1])",
]


def run(M, src):
    ns = public(M)
    g = M.concrete.guess
    ns.update(vars(g))
    ns["ggf"] = g.guess_generating_function
    try:
        r = eval(src, ns)
        return (
            repr(r) if isinstance(r, list) and r and isinstance(r[0], int) else str(r)
        )
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_guess(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize(
    "text", ["0", "3", "-7", "22/7", "-22/7", "0.333333333333333", "1.414213562373095"]
)
@pytest.mark.parametrize("limit", [0, 2, 10, 10000])
def test_rationalize(text, limit):
    def run(lib, guess):
        return str(guess.rationalize(lib.sympify(text), limit))

    assert run(sympy_bela, rg) == run(sympy, sg)


@pytest.mark.parametrize("dps", [15, 30, 60])
def test_mpmath(dps):
    with mp.workdps(dps):
        for text in ["0.333333333333333", "-1.23456789", "0.125"]:
            value = mp.mpf(text)
            assert str(rg.rationalize(value)) == str(sg.rationalize(value))


@pytest.mark.parametrize(
    "operation", ["find_simple_recurrence_vector", "guess_generating_function_rational"]
)
def test_unsized_input_is_not_silently_materialized(operation):
    with pytest.raises(TypeError, match="has no len"):
        getattr(rg, operation)(iter([1, 1, 1, 1]))


def test_rational_numeric_x_keeps_builtin_float_result():
    for x in (2, 2.0):
        result = rg.guess_generating_function_rational([1] * 6, x)
        assert type(result) is float
        assert result == -1.0
    result = rg.guess_generating_function_rational([1] * 6, sympy_bela.Integer(2))
    assert result is sympy_bela.Integer(-1)


def test_recurrence_coefficients_are_python_ints():
    result = rg.find_simple_recurrence_vector([0, 1, 1, 2, 3, 5, 8, 13])
    assert result == [1, -1, -1]
    assert all(type(v) is int for v in result)


@pytest.mark.parametrize(
    "values", [[0] * 8, [1.0, 2.0, 4.0, 8.0, 16.0, 32.0], [1, 2, 6, 24, 120, 720]]
)
def test_real_input_and_no_recurrence(values):
    for operation in (
        "find_simple_recurrence_vector",
        "guess_generating_function_rational",
    ):
        assert str(getattr(rg, operation)(values)) == str(
            getattr(sg, operation)(values)
        )


def test_exact_rational_sequence():
    actual = rg.guess_generating_function_rational(
        [sympy_bela.Rational(1, 2**n) for n in range(8)]
    )
    expected = sg.guess_generating_function_rational(
        [sympy.Rational(1, 2**n) for n in range(8)]
    )
    assert str(actual) == str(expected)


def test_recurrence_default_and_explicit_function_heads():
    values = [0, 1, 1, 2, 3, 5, 8, 13]
    assert str(rg.find_simple_recurrence(values)) == str(
        sg.find_simple_recurrence(values)
    )
    assert str(rg.find_simple_recurrence(values, sympy_bela.sin, sympy_bela.Symbol("i"))) == str(
        sg.find_simple_recurrence(values, sympy.sin, sympy.Symbol("i"))
    )
