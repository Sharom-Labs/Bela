"""`AssumptionsContext.add` against SymPy: values, binding and real predicates."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


def module(lib):
    return importlib.import_module(f"{lib}.assumptions.assume")


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001
        return type(exc).__name__, str(exc)


def test_signature_and_registry():
    assert str(inspect.signature(module("sympy_bela").AssumptionsContext.add)) == str(
        inspect.signature(module("sympy").AssumptionsContext.add)
    )


@pytest.mark.parametrize(
    "values",
    [
        (),
        (1,),
        (1, 2, 1),
        (None, False, True),
        ([],),
        (1, [], 2),
        ({},),
        (set(),),
        ({1},),
        ((1, 2),),
    ],
)
def test_values_and_partial_mutation(values):
    def run(lib):
        context = module(lib).AssumptionsContext()
        result = outcome(context.add, *values)
        return result, set(context)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("receiver", [None, 1, [], {}, set(), frozenset()])
@pytest.mark.parametrize("values", [(), (1,)])
def test_unbound_receiver(receiver, values):
    assert outcome(
        module("sympy_bela").AssumptionsContext.add, receiver, *values
    ) == outcome(module("sympy").AssumptionsContext.add, receiver, *values)


@pytest.mark.parametrize(
    "args,kwargs",
    [
        ([], {}),
        ([], {"unknown": 1}),
        ([None], {"assumptions": []}),
        ([None], {"self": None}),
    ],
)
def test_binding(args, kwargs):
    assert outcome(
        module("sympy_bela").AssumptionsContext.add, *args, **kwargs
    ) == outcome(module("sympy").AssumptionsContext.add, *args, **kwargs)


def test_real_predicates_and_ask_context():
    def run(lib):
        root = import_compat(lib)
        x = root.Symbol("x")
        context = module(lib).AssumptionsContext()
        assert context.add(root.Q.positive(x), root.Q.integer(x)) is None
        return (
            sorted(map(str, context)),
            root.ask(root.Q.real(x), context=context),
            root.ask(root.Q.integer(x), context=context),
        )

    assert run("sympy_bela") == run("sympy")


def test_assuming_leaves_nothing_behind_after_a_wrong_argument():
    from sympy_bela.sympy import Q, Symbol, ask, assuming

    facts = module("sympy_bela").global_assumptions
    x, before = Symbol("x"), set(facts)
    with pytest.raises(TypeError), assuming(Q.positive(x), []):
        pass
    assert set(facts) == before
    assert ask(Q.positive(x)) is None
