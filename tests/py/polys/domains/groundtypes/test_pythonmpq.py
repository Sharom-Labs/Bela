"""PythonMPQ and QQ construction from every source type, and boolean-source
arithmetic, against SymPy."""

import importlib
import pickle
from decimal import Decimal
from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "(True,)",
    "(False,)",
    "(0,)",
    "(1,)",
    "(-2,)",
    "(2**200,)",
    "(True,None)",
    "(False,None)",
    "(True,True)",
    "(False,True)",
    "(True,-2)",
    "(False,False)",
    "(2,0)",
    "(-2,0)",
    "(0,0)",
    "(2,4)",
    "(2,-4)",
    "(0.5,)",
    "(float('nan'),)",
    "(float('inf'),)",
    "('1/2',)",
    "('1.25e-2',)",
    "('  -1_2 / 3  ',)",
    "('.5e2',)",
    "('١٢/٣',)",
    "('1e-3',)",
    "('1__2',)",
    "('1/0',)",
    "('0/0',)",
    "(Fraction(2,3),)",
    "(Decimal('0.125'),)",
    "(Decimal('NaN'),)",
    "(Decimal('Infinity'),)",
    "(Decimal('Infinity'),2)",
    "([],)",
    "(None,)",
    "(R(True),)",
    "(R(False),)",
    "(Q(True),)",
    "(Q(False),)",
]


def describe(q):
    return (
        repr(q),
        str(q),
        type(q.numerator).__name__,
        repr(q.numerator),
        type(q.denominator).__name__,
        repr(q.denominator),
        pickle.loads(pickle.dumps(q)) == q,
        hash(q),
        int(q),
    )


def observe(module, source, path="dtype"):
    r = importlib.import_module(module.__name__ + ".external.pythonmpq").PythonMPQ
    args = eval(
        source, {"R": r, "Q": module.QQ, "Decimal": Decimal, "Fraction": Fraction}
    )
    try:
        ctor = (
            r
            if path == "dtype"
            else module.QQ
            if path == "call"
            else getattr(module.QQ, path)
        )
        return "ok", describe(ctor(*args))
    except Exception as error:  # noqa: BLE001 - exact differential exception protocol
        return type(error).__name__, str(error)


@pytest.mark.parametrize("path", ["dtype", "call", "new", "normal"])
@pytest.mark.parametrize("source", CASES)
def test_mpq_construction_source(path, source):
    assert observe(sympy_bela, source, path) == observe(sympy, source, path)


@pytest.mark.parametrize("source", [True, False])
def test_boolean_source_arithmetic_is_not_metadata_arithmetic(source):
    for operation in (
        lambda q: +q,
        lambda q: -q,
        abs,
        lambda q: q + 0,
        lambda q: q * 1,
    ):
        expected = operation(sympy.QQ(source))
        actual = operation(sympy_bela.QQ(source))
        assert describe(actual) == describe(expected)
