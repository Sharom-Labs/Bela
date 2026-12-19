"""`sample_iter` callback, seed and lazy-state contracts on the installed implementation."""

import importlib

import pytest
from sympy_bela.sympy.stats import Normal


@pytest.fixture
def sampler(monkeypatch):
    pytest.importorskip("numpy")
    rv = importlib.import_module("sympy_bela.sympy.stats.rv")
    lambdify = importlib.import_module("sympy_bela.sympy.utilities.lambdify")
    x = Normal("st1_trace_X", 0, 1)
    condition = x > 0
    events = []
    seed = object()
    state = {
        "batches": [],
        "condition": lambda value: value > 0,
        "evaluate": lambda value: value,
        "expression": x,
    }

    def draw(self, size=(), library="scipy", seed=None):
        events.append(("draw", size, library, seed))
        state.get("before_draw", lambda: None)()
        values = state["batches"].pop(0)
        return None if values is None else state.get("batch_type", dict)({x: values})

    def compile(arguments, expression, **kwargs):
        if expression == condition:

            def given(value):
                events.append(("condition", value))
                return state["condition"](value)

            return given

        def evaluate(value):
            events.append(("evaluate", value))
            return state["evaluate"](value)

        return evaluate

    # Keep real probability-space construction and all real adapter setup;
    # substitute only the actual optional backend and lambdify callbacks.
    ps = rv.pspace(x)
    monkeypatch.setattr(type(ps), "sample", draw)
    monkeypatch.setattr(lambdify, "lambdify", compile)

    def make(limit, *, conditional=True, size=()):
        return rv.sample_iter(
            x,
            condition if conditional else None,
            size=size,
            library="numpy",
            numsamples=limit,
            seed=seed,
        )

    return make, state, events, seed


def test_callback_cannot_reenter_or_iterate_mutably_borrowed_iterator(sampler):
    make, state, _, _ = sampler
    state["batches"] = [[3]]
    iterator = make(1)

    def evaluate(value):
        with pytest.raises(RuntimeError):
            next(iterator)
        with pytest.raises(RuntimeError):
            iter(iterator)
        return value

    state["evaluate"] = evaluate
    assert next(iterator) == 3


@pytest.mark.parametrize("library", ["numpy", "scipy"])
def test_real_backend_retains_rng_identity_consumption_and_finite_draw(library):
    numpy = pytest.importorskip("numpy")
    pytest.importorskip(library)
    from sympy_bela.sympy.stats.rv import sample_iter

    x = Normal("st1_real_seed_X", 0, 1)
    rng = numpy.random.default_rng(2026)
    reference = numpy.random.default_rng(2026)
    expected = reference.normal(size=3)
    iterator = sample_iter(x, size=(), library=library, numsamples=3, seed=rng)
    # Backend execution stays lazy and consumes exactly one finite batch.
    assert rng.bit_generator.state != reference.bit_generator.state
    result = list(iterator)
    assert numpy.array_equal(numpy.asarray(result, dtype=float), expected)
    assert rng.bit_generator.state == reference.bit_generator.state
