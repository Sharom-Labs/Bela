"""`register_many`: public dispatch, binding errors and signatures."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


def owner(lib):
    return importlib.import_module(f"{lib}.assumptions.assume")


def unbound(lib):
    return owner(lib).Predicate.register_many.__func__


def result(fn, *args, **kwargs):
    try:
        return fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- compare arbitrary public errors
        return type(exc).__name__, str(exc)


def test_signature_and_table():
    native = owner("sympy_bela").Predicate.register_many
    reference = owner("sympy").Predicate.register_many
    assert str(inspect.signature(native)) == str(inspect.signature(reference))


@pytest.mark.parametrize(
    ("args", "kwargs"),
    [
        ([], {}),
        ([1, 2], {}),
        ([], {"bad": None}),
        ([], {"func": None}),
        ([None], {"func": None}),
    ],
)
def test_inner_binding_errors(args, kwargs):
    decorators = [unbound(lib)(None) for lib in ["sympy", "sympy_bela"]]
    answers = [result(fn, *args, **kwargs) for fn in decorators]
    assert answers[0] == answers[1]


def test_empty_signatures_ignore_the_receiver():
    for lib in ["sympy", "sympy_bela"]:
        assert unbound(lib)(None)(object()) is None
        assert unbound(lib)(None, option=1)(object()) is None


def test_public_predicate_dispatch_with_sequence_types():
    answers = []
    for lib in ["sympy", "sympy_bela"]:
        root = import_compat(lib)

        class P(root.Predicate):
            pass

        p = P()

        def handler(expr, assumptions):
            return True

        assert P.register_many([root.Symbol], (root.Integer,))(handler) is None
        answers.append((root.ask(p(root.Symbol("x"))), root.ask(p(root.Integer(2)))))
    assert answers[0] == answers[1] == (True, True)


def test_user_predicate_srepr_uses_the_dialect_predicate_name():
    from sympy_bela import sympy as sp

    class UserPredicate(sp.Predicate):
        name = "custom_test"

        def _sympystr(self, printer):
            return "custom test label"

    predicate = UserPredicate()
    x = sp.Symbol("x")
    assert str(predicate) == "custom test label"
    assert sp.srepr(predicate) == "Q.custom_test"
    assert sp.srepr(predicate(x)) == "AppliedPredicate(Q.custom_test, Symbol('x'))"
