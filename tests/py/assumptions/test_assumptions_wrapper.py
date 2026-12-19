"""`assumptions.wrapper` against SymPy: predicate queries, methods and binding."""

import importlib
from types import SimpleNamespace

import pytest
import sympy as sp
import sympy_bela.sympy as rs
from compat_imports import import_compat


def owner(root):
    return importlib.import_module(root + ".assumptions.wrapper")


def error(function, *args, **kwargs):
    try:
        function(*args, **kwargs)
    except (TypeError, AttributeError, NameError) as exc:
        return type(exc).__name__, str(exc)
    pytest.fail("expected an exception")


@pytest.mark.parametrize("fact", ["positive", "negative", "integer", "even", "real"])
@pytest.mark.parametrize("assumption", ["positive", "negative", "even", "real"])
def test_actual_predicate_queries(fact, assumption):
    observations = []
    for root in ("sympy_bela", "sympy"):
        lib = import_compat(root)
        x = lib.Symbol("x")
        condition = getattr(lib.Q, assumption)(x)
        method = owner(root).make_eval_method(fact)
        observations.append(method(SimpleNamespace(expr=x, assumptions=condition)))
    assert observations[0] is observations[1]


@pytest.mark.parametrize("fact", ["positive", "negative", "integer", "odd", "real"])
def test_actual_wrapper_methods_and_assumption_cache(fact):
    observations = []
    for root in ("sympy_bela", "sympy"):
        lib = import_compat(root)
        module = owner(root)
        x = lib.Symbol("x")
        wrapped = module.AssumptionsWrapper(x, lib.Q.even(x))
        observations.append(
            (
                getattr(wrapped, "_eval_is_" + fact)(),
                getattr(wrapped, "is_" + fact),
            )
        )
    assert observations[0] == observations[1]


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [((), {}), ((1, 2), {}), ((1,), {"fact": 2}), ((), {"wrong": 1})],
)
def test_factory_binding(args, kwargs):
    assert error(owner("sympy_bela").make_eval_method, *args, **kwargs) == error(
        owner("sympy").make_eval_method, *args, **kwargs
    )


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [((), {}), ((1, 2), {}), ((1,), {"self": 2}), ((), {"wrong": 1})],
)
def test_method_binding(args, kwargs):
    assert error(owner("sympy_bela").make_eval_method(None), *args, **kwargs) == error(
        owner("sympy").make_eval_method(None), *args, **kwargs
    )


@pytest.mark.parametrize(
    "kind", ["is_extended_real", "is_extended_nonnegative", "is_infinite"]
)
def test_query_none_and_assumptions(kind):
    def run(lib):
        mod = importlib.import_module(f"{lib.__name__}.assumptions.wrapper")
        x = lib.Symbol("x")
        fn = getattr(mod, kind)
        with pytest.raises(AttributeError):
            fn(2)
        return fn(lib.oo), fn(x), fn(x, lib.Q.positive(x))

    assert run(rs) == run(sp)
