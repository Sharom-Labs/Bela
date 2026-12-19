"""``pretty`` of a ``RandomDomain`` and of ``Expectation``, ``Variance``,
``Probability`` and ``Covariance``, and the commutativity of products and
sums of them, against SymPy's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def sub(module, name):
    return importlib.import_module(f"{module.__name__}.{name}")


STATS_CASES = [
    "where(Normal('x1', 0, 1) > 0)",
    "where(Die('d1', 6) > 4)",
    "pspace(Tuple(Exponential('a', 1), Exponential('b', 1))).domain",
    "Expectation(Normal('X', mu, sigma))",
    "Variance(Normal('X', mu, sigma))",
    "Probability(Normal('X', mu, sigma) > 0)",
    "Covariance(Normal('X', mu, sigma), Normal('Y', mu, sigma))",
    "Expectation(Normal('X', mu, sigma)**2 + 1)",
]


@pytest.mark.parametrize("source", STATS_CASES)
def test_stats_pretty(source, sympy_reference):
    def run(module):
        st = sub(module, "stats")
        ns = {k: getattr(st, k) for k in dir(st) if not k.startswith("_")}
        ns["Tuple"] = module.Tuple
        ns["mu"] = module.Symbol("mu")
        ns["sigma"] = module.Symbol("sigma", positive=True)
        e = eval(source, ns)
        return (
            module.pretty(e, use_unicode=False),
            module.pretty(e, use_unicode=True),
        )

    expected = sympy_reference.expected_value(
        ("test_stats_pretty", source), lambda: run(sympy)
    )
    assert list(run(sympy_bela)) == list(expected)


COMMUTATIVE_CASES = [
    "Expectation(X)*Identity(2)",
    "Variance(X)*Identity(2)",
    "Covariance(X, Y)*Identity(2)",
    "a*b",
    "a*c",
    "c*d",
    "a + b",
    "a + c",
    "c + d",
]


@pytest.mark.parametrize("source", COMMUTATIVE_CASES)
def test_eval_is_commutative(source, sympy_reference):
    def run(module):
        st = sub(module, "stats")
        rv = sub(module, "stats.rv")
        ns = {
            "Expectation": st.Expectation,
            "Variance": st.Variance,
            "Covariance": st.Covariance,
            "Identity": module.Identity,
            "X": rv.RandomSymbol(module.Symbol("X")),
            "Y": rv.RandomSymbol(module.Symbol("Y")),
            "a": module.Symbol("a"),
            "b": module.Symbol("b"),
            "c": module.Symbol("c", commutative=False),
            "d": module.Symbol("d", commutative=False),
        }
        e = eval(source, ns)
        return type(e).__name__, e._eval_is_commutative(), e.is_commutative

    expected = sympy_reference.expected_value(
        ("test_eval_is_commutative", source), lambda: run(sympy)
    )
    assert list(run(sympy_bela)) == list(expected)
