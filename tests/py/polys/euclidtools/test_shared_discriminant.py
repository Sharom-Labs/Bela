"""Discriminant input protocols and insertion order, against unmodified SymPy."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def function(library):
    return importlib.import_module(
        f"{library.__name__}.polys.numberfields.utilities"
    ).extract_fundamental_discriminant


def record(call):
    try:
        result = call()
    except Exception as error:  # noqa: BLE001 - the exception is the outcome
        return (
            type(error).__name__,
            str(error),
            tuple((type(a).__name__, str(a)) for a in error.args),
        )
    assert type(result) is tuple
    assert all(type(d) is dict for d in result)
    return tuple(
        tuple((type(p).__name__, p, type(e).__name__, e) for p, e in d.items())
        for d in result
    )


@pytest.mark.parametrize("n", range(-80, 81))
@pytest.mark.parametrize("keyword", [False, True])
def test_integer_results_and_dictionary_order(n, keyword):
    def run(library):
        f = function(library)
        return record(lambda: f(a=n) if keyword else f(n))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "make",
    [
        lambda s: True,
        lambda s: False,
        lambda s: 0.0,
        lambda s: -0.0,
        lambda s: 1.0,
        lambda s: 4.0,
        lambda s: -3.0,
        lambda s: float("inf"),
        lambda s: float("nan"),
        lambda s: s.Float(0),
        lambda s: s.Float(1),
        lambda s: s.Float(4),
        lambda s: s.Rational(1, 2),
        lambda s: s.S.true,
        lambda s: s.I,
        lambda s: s.Symbol("x"),
        lambda s: s.QQ(4),
        lambda s: s.GF(5)(4),
        lambda s: s.Poly(s.Symbol("x")),
        lambda s: s.Poly(s.Symbol("x"), modulus=2),
        lambda s: s.Matrix([[0, 1], [4, 5]]),
        lambda s: None,
        lambda s: [],
        lambda s: "4",
        lambda s: 4j,
    ],
)
def test_nonnative_and_noninteger_input_rules(make):
    def run(library):
        return record(lambda: function(library)(make(library)))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("n", [0, 1, False, True, 0.0, 1.0])
def test_constant_results_have_fresh_independent_dictionaries(n):
    f = function(sympy_bela)
    a, b = f(n), f(n)
    assert a[0] is not a[1]
    assert a[0] is not b[0] and a[1] is not b[1]
    a[0]["changed"] = True
    assert "changed" not in b[0] and "changed" not in a[1]


@pytest.mark.parametrize("shape", ["list", "tuple", "dict"])
def test_modulo_results_are_not_recursively_snapshotted(shape):
    def run(library):
        cycle = []
        cycle.append(cycle)
        result = {"list": cycle, "tuple": (cycle,), "dict": {"cycle": cycle}}[shape]

        class Operand:
            def __mod__(self, other):
                return result

        return record(lambda: function(library)(Operand()))

    assert run(sympy_bela) == run(sympy)
