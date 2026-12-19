"""Function head metadata and sequence method parameter names survive transport."""

import importlib
import inspect

from sympy_bela.sympy import Function, SeqFormula, SeqPer, Symbol, diff, exp, oo

formal = importlib.import_module("sympy_bela.sympy.series.formal")


def test_recurrence_returns_the_actual_head():
    x, k = Symbol("x"), Symbol("k")
    f = Function("f")
    r = Function("r", positive=True)
    equation = diff(f(x), x) - f(x)
    args = (equation, r, k)
    result = formal.exp_re(*args)
    assert result == -r(k) + r(k + 1)


def test_sequence_coefficient_names():
    n = Symbol("n")
    ours = importlib.import_module("sympy_bela.sympy.series.sequences")
    reference = importlib.import_module("sympy.series.sequences")
    for name in ("SeqPer", "SeqFormula", "EmptySequence"):
        assert inspect.signature(getattr(ours, name).coeff_mul) == inspect.signature(
            getattr(reference, name).coeff_mul
        )
    assert SeqFormula(n, (n, 0, oo)).coeff_mul(coeff=2) == SeqFormula(2 * n, (n, 0, oo))
    assert SeqPer((1, 2), (n, 0, oo)).coeff_mul(coeff=3) == SeqPer((3, 6), (n, 0, oo))


def test_simple_de_iterator_owns_its_state():
    x = Symbol("x")
    g = Function("g")
    iterator = formal.simpleDE(exp(x), x, g, order=2)
    del g
    assert len(list(iterator)) == 2
