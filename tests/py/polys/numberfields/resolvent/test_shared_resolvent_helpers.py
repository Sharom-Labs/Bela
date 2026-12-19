"""Galois-resolvent helpers: presentation (wrap) and resolvent lookup."""

import importlib
import subprocess
import sys
import textwrap

import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys.numberfields.galois_resolvents import get_resolvent_by_lookup


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("text", [[" ", "a"], [], [" "]])
def test_resolvent_wrap_native_list_cursor_advances(library, text):
    """Bound replay before it can become an unbounded allocation loop."""
    module = importlib.import_module(library + ".polys.numberfields.galois_resolvents")
    columns = []

    class Width:
        def __lt__(self, column):
            columns.append(column)
            if len(columns) > 4:
                raise AssertionError("native iterator replayed its first item")
            return False

    assert module.wrap(text, Width()) == "".join(text)
    assert columns == ([0] if text else [])


def test_leading_coefficient_is_deliberately_ignored():
    x = sympy_bela.Symbol("x")
    for number in (0, 1):
        assert get_resolvent_by_lookup(
            sympy_bela.Poly(x**4 + x + 3, x), number
        ) == get_resolvent_by_lookup(sympy_bela.Poly(7 * x**4 + x + 3, x), number)


def test_numeric_lookup_key_and_keyerror_argument():
    f = get_resolvent_by_lookup
    x = sympy_bela.Symbol("x")
    p = sympy_bela.Poly(x**4 + x + 3, x)
    assert f(p, True) == f(p, 1.0) == f(p, sympy_bela.Integer(1))
    for number in (2, "1", None, 1.5):
        with pytest.raises(KeyError) as exc:
            f(p, number)
        assert exc.value.args == ((4, number),)


def test_result_domains_do_not_leak_across_calls():
    f = get_resolvent_by_lookup
    x = sympy_bela.Symbol("x")
    p = sympy_bela.Poly(x**4 + x + 3, x)
    expected = f(p, 0)
    for tail in (sympy_bela.Rational(1, 3), sympy_bela.Float("0.1"), sympy_bela.sqrt(2)):
        out = f(sympy_bela.Poly(x**4 + tail * x + 3, x), 0)
        assert out[0] == 1
    assert f(p, 0) == expected


def test_native_iterator_consumption_finishes_instead_of_reexporting_cursor():
    # The old bridge restarted a native list_iterator on every next_object,
    # growing wrap's output until the process was killed. Bound the regression.
    script = textwrap.dedent("""\
        from sympy.polys.numberfields.galois_resolvents import wrap as expected
        from sympy_bela.sympy.polys.numberfields.galois_resolvents import wrap as actual
        for text in [[], ['a', ' ', 'b'], ('a', ' ', 'b'), ['a', 2]]:
            for width in [-1, 0, 2, 80, None]:
                try:
                    value = expected(text, width=width)
                except TypeError as source:
                    try:
                        actual(text, width=width)
                    except TypeError as target:
                        assert str(target) == str(source)
                    else:
                        raise AssertionError('missing TypeError')
                else:
                    assert actual(text, width=width) == value
        """)
    subprocess.run(
        [sys.executable, "-c", script], check=True, capture_output=True, timeout=5
    )
