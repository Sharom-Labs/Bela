"""cacheit shares keys by equality, not the visible Subs representative."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def clear(module):
    import_module(module.__name__ + ".core.cache").clear_cache()


def aliases(module):
    x, y = module.symbols("key_x key_y")
    f = module.Function("key_f")
    return module.Subs(f(x), x, 0), module.Subs(f(y), y, 0)


@pytest.mark.parametrize("api", ["default", "omitted", "positional", "keyword"])
def test_sort_key_alias(api, sympy_reference):
    def run(module):
        clear(module)
        a, b = aliases(module)

        def key(e):
            if api == "default":
                return module.default_sort_key(e)
            if api == "omitted":
                return e.sort_key()
            if api == "positional":
                return e.sort_key(None)
            return e.sort_key(order=None)

        first = key(a)
        immediate = key(b)
        return tuple(map(repr, (first, immediate)))

    expected = sympy_reference.expected_value(
        ("test_sort_key_alias", api), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize(
    "left", ["default", "omitted", "positional", "keyword", "nested"]
)
@pytest.mark.parametrize(
    "right", ["default", "omitted", "positional", "keyword", "nested"]
)
def test_sort_key_call_signatures(left, right, sympy_reference):
    def run(module):
        clear(module)
        a, b = aliases(module)

        def key(e, api):
            if api == "default":
                return module.default_sort_key(e)
            if api == "omitted":
                return e.sort_key()
            if api == "positional":
                return e.sort_key(None)
            if api == "keyword":
                return e.sort_key(order=None)
            return module.default_sort_key(module.Tuple(e))[1][1][0]

        ka, kb = key(a, left), key(b, right)
        return repr(ka), repr(kb), ka == kb, hash(ka) == hash(kb)

    expected = sympy_reference.expected_value(
        (
            "test_sort_key_call_signatures",
            left,
            right,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected


def test_sort_key_clear_keeps_old_key_immutable(sympy_reference):
    def run(module):
        clear(module)
        a, b = aliases(module)
        before = module.default_sort_key(a)
        before_hash = hash(before)
        clear(module)
        after = module.default_sort_key(b)
        return (
            isinstance(before, tuple),
            before_hash == hash(before),
            before == after,
            repr(before),
            repr(after),
        )

    expected = sympy_reference.expected_value(
        ("test_sort_key_clear_keeps_old_key_immutable",), lambda: run(sympy)
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize(
    "source",
    [
        "x",
        "Rational(2,3)",
        'Float("0.5",30)',
        "sin(x)",
        "x+1",
        "x**2",
        "Tuple(x,1)",
        "Eq(x,1)",
        "FiniteSet(x,1)",
    ],
)
def test_sort_key_is_immutable_tuple(source, sympy_reference):
    def run(module):
        clear(module)
        ns = vars(module).copy()
        ns["x"] = module.Symbol("x")
        key = module.default_sort_key(eval(source, ns))
        return isinstance(key, tuple), repr(key)

    expected = sympy_reference.expected_value(
        (
            "test_sort_key_is_immutable_tuple",
            source,
        ),
        lambda: run(sympy),
    )
    assert run(sympy_bela) == expected
