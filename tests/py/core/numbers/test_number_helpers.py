"""Number helpers and methods against SymPy: `mpf_norm`, `Float._new`,
`equal_valued`, `igcd`, `gcd`/`lcm`/`cofactors`, `factors`, `floor`/
`ceiling`, copies and pickles of numbers, and `AlgebraicNumber`
simplification."""

import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome
from sympy_bela.sympy.core.numbers import equal_valued


def _helpers(m):
    from importlib import import_module

    numbers = import_module(m.__name__ + ".core.numbers")
    F = m.Float
    return [
        tuple(int(i) for i in numbers.mpf_norm((0, 255, -3, 8), 4)),
        numbers.mpf_norm((0, 0, -456, -2), 53)[2:],
        str(F._new((0, 0, 0, 0), 10)),
        str(F._new((0, 5, -2, 3), 53)),
        str(F._new((0, 0, -123, -1), 53)),
        str(m.Rational(" 3 / 4")),
    ]


def test_helpers_as_sympy():
    assert _helpers(sympy_bela) == _helpers(sympy)


@pytest.mark.parametrize("cls", ["Number", "Rational"])
@pytest.mark.parametrize("op", ["gcd", "lcm", "cofactors"])
@pytest.mark.parametrize(
    "a,b", [("2/3", "4/9"), ("-2/3", "4/9"), ("0", "0"), ("1.25", "2")]
)
def test_number_gcd_lcm_cofactors(cls, op, a, b):
    def run(lib):
        f = getattr(getattr(lib, cls), op)
        try:
            return str(f(lib.sympify(a), lib.sympify(b)))
        except (AttributeError, ZeroDivisionError) as exc:
            return type(exc).__name__, str(exc)

    assert run(sympy_bela) == run(sympy)


def _factors_outcome(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- compare public exception classes/messages
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "value,options",
    [
        ("12/35", {}),
        ("12/35", {"visual": True}),
        ("12/35", {"limit": 2}),
        ("12/35", {"use_trial": False, "use_rho": True}),
        ("12/35", {"use_trial": False, "use_rho": False, "use_pm1": False}),
        *(
            (value, {"visual": visual})
            for value in (1, 12, -15)
            for visual in (False, True)
        ),
    ],
)
def test_number_factors(value, options):
    def result(lib):
        if isinstance(value, str):
            return _factors_outcome(
                lambda: lib.Rational.factors(lib.Rational(value), **options)
            )
        return _factors_outcome(lambda: lib.Integer(value).factors(**options))

    assert result(sympy_bela) == result(sympy)


@pytest.mark.parametrize(
    "src",
    [
        "simplify(AlgebraicNumber(sqrt(2) + 1))",
        "simplify(AlgebraicNumber(sqrt(2)), ratio=0)",
    ],
)
def test_algebraic_number_simplify(src, sympy_reference):
    def run(M):
        from module_namespace import public

        try:
            return M.srepr(eval(src, public(M)))
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}: {e}"

    expected = expected_outcome(sympy_reference, src, lambda: run(sympy))
    assert run(sympy_bela) == expected


def test_equal_valued_exact_binary_float_comparison():
    assert equal_valued(sympy_bela.Float("0.5", 80), sympy_bela.Rational(1, 2))
    assert not equal_valued(sympy_bela.Float("0.1", 80), sympy_bela.Rational(1, 10))
    assert equal_valued(sympy_bela.Float("2", 10), sympy_bela.Float("2", 80))


@pytest.mark.parametrize(
    "a,b", [(1, 1), (1, 2), (sympy_bela.Symbol("x"), sympy_bela.Symbol("x"))]
)
def test_equal_valued_results_are_bools(a, b):
    assert type(equal_valued(a, b)) is bool


def test_equal_valued_preserves_symbol_equality_override():
    class EqualSymbol(sympy_bela.Symbol):
        def __eq__(self, other):
            return True

        __hash__ = sympy_bela.Symbol.__hash__

    assert equal_valued(EqualSymbol("lhs"), sympy_bela.Symbol("rhs"))


@pytest.mark.parametrize("values", [(12, 18), (-12, 18, 30), (2**100, 2**80)])
def test_igcd_values_and_int_type(values):
    assert sympy_bela.igcd(*values) == sympy.igcd(*values)
    assert type(sympy_bela.igcd(*values)) is int


@pytest.mark.parametrize("method", ["floor", "ceiling"])
def test_number_floor_ceiling_signature_and_base_errors(method):
    fn = getattr(sympy_bela.Number, method)
    assert inspect.signature(fn) == inspect.signature(getattr(sympy.Number, method))
    for obj in [None, 1, False, [], "x"]:
        with pytest.raises(NotImplementedError) as expected:
            getattr(sympy.Number, method)(obj)
        with pytest.raises(NotImplementedError) as actual:
            fn(obj)
        assert str(actual.value) == str(expected.value)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_number_concrete_floor_ceiling_overrides(lib):
    for obj in [lib.Integer(2), lib.Rational(3, 2), lib.Float("1.5")]:
        assert obj.floor() in [1, 2]
        assert obj.ceiling() == 2
        with pytest.raises(NotImplementedError, match="needs .floor"):
            lib.Number.floor(obj)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_number_copy_and_pickle(lib):
    import copy
    import pickle

    for obj in [lib.Integer(2), lib.Rational(3, 2), lib.Float("1.5")]:
        for clone in [
            copy.copy(obj),
            copy.deepcopy(obj),
            *(pickle.loads(pickle.dumps(obj, p)) for p in range(2, 6)),
        ]:
            assert type(clone) is type(obj)
            assert clone == obj
            assert clone.floor() == obj.floor()
