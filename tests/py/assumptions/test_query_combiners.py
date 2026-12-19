"""Query combiner short circuits and SAT inference truth values."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def result(call):
    try:
        return ("ok", str(call()))
    except Exception as e:  # noqa: BLE001 -- reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("name", ["ask_all", "ask_any"])
@pytest.mark.parametrize(
    "queries",
    [
        [],
        ["True"],
        ["False"],
        ["Q.positive(x)"],
        ["Q.positive(x)", "False"],
        ["Q.positive(x)", "True"],
        ["Q.positive(x)", "Q.integer(x)"],
    ],
)
@pytest.mark.parametrize("asm", ["True", "False", "Q.positive(x)", "Q.integer(x)"])
def test_queries(name, queries, asm):
    def run(lib):
        f = getattr(
            importlib.import_module(f"{lib.__name__}.assumptions.handlers.common"), name
        )
        qs = [lib.sympify(q) for q in queries]
        return result(lambda: f(*qs, assumptions=lib.sympify(asm)))

    assert run(sr) == run(sp)


@pytest.mark.parametrize("prop", ["x", "~x", "y", "True", "False"])
@pytest.mark.parametrize("asm", ["True", "False", "x", "y"])
@pytest.mark.parametrize(
    "fact", ["True", "Implies(x,y)", "Implies(y,x)", "Equivalent(x,y)"]
)
def test_full_inference(prop, asm, fact):
    def run(lib):
        f = importlib.import_module(
            f"{lib.__name__}.assumptions.facts"
        ).ask_full_inference
        return result(lambda: f(lib.sympify(prop), lib.sympify(asm), lib.sympify(fact)))

    assert run(sr) == run(sp)
