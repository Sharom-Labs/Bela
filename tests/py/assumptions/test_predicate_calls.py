"""Predicate calls: arity, strict sympification and keyword binding vs SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def outcome(function):
    try:
        value = function()
        return type(value).__name__, str(value)
    except (
        TypeError,
        ValueError,
        NotImplementedError,
        sympy.SympifyError,
        sympy_bela.SympifyError,
    ) as error:
        return type(error).__name__, str(error)


# Public calls of Q.is_true and an undefined Predicate use the generic
# Predicate.__call__ signature instead of SymPy's IsTruePredicate.__call__(arg)
# and UndefinedPredicate.__call__(expr): wrong arity and keyword errors.
SIGNATURE_GAP = pytest.mark.xfail(
    strict=True, reason="Predicate subclass __call__ signatures not followed"
)


def head(library, name):
    return library.Predicate("P") if name == "P" else getattr(library.Q, name)


@pytest.mark.parametrize("name", ["real", "integer", "eq", "lt", "is_true", "P"])
@pytest.mark.parametrize("arguments", [(), ("x",), ("x", "y")])
def test_predicate_arities_and_results_against_sympy(name, arguments, request):
    if name in ("is_true", "P") and len(arguments) != 1:
        request.applymarker(SIGNATURE_GAP)
    args = tuple(sympy_bela.Symbol(arg) for arg in arguments)
    expected = outcome(
        lambda: head(sympy, name)(*(sympy.Symbol(arg) for arg in arguments))
    )
    assert outcome(lambda: head(sympy_bela, name)(*args)) == expected


@pytest.mark.parametrize("argument", ["x", None, [], 2, True, (2, 3)])
def test_predicate_strict_sympification(argument):
    expected = outcome(lambda: sympy.Q.real(argument))
    assert outcome(lambda: sympy_bela.Q.real(argument)) == expected


def test_is_true_keeps_predicates_and_converts_relations():
    x, y = sympy_bela.symbols("x y")
    proposition = sympy_bela.Q.real(x)
    assert sympy_bela.Q.is_true(proposition) is proposition
    assert sympy_bela.Q.is_true(sympy_bela.Eq(x, y)) == sympy_bela.Q.eq(x, y)


@pytest.mark.parametrize("name", ["real", "eq", "is_true", "P"])
@pytest.mark.parametrize("keyword", ["arg", "expr", "unknown"])
@pytest.mark.parametrize("positional", [False, True])
def test_predicate_keyword_binding_against_sympy(name, keyword, positional, request):
    if name in ("is_true", "P"):
        request.applymarker(SIGNATURE_GAP)
    native_x = sympy_bela.Symbol("x")
    source_x = sympy.Symbol("x")
    native_args = (native_x,) if positional else ()
    source_args = (source_x,) if positional else ()
    expected = outcome(lambda: head(sympy, name)(*source_args, **{keyword: source_x}))
    assert (
        outcome(lambda: head(sympy_bela, name)(*native_args, **{keyword: native_x}))
        == expected
    )
