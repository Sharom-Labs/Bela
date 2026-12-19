"""Inherited MatrixSymbol construction must preserve class and matrix semantics."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def observe(m, code):
    class CustomSymbol(m.MatrixSymbol):
        def as_explicit(self):
            return m.ImmutableMatrix([[1, 2], [3, 4]])

    class OtherSymbol(m.MatrixSymbol):
        pass

    n = m.Symbol("n", integer=True, positive=True)
    a = CustomSymbol("X", 2, 2)
    b = m.MatrixSymbol("Y", 2, 2)
    ns = {
        "m": m,
        "a": a,
        "b": b,
        "n": n,
        "CustomSymbol": CustomSymbol,
        "OtherSymbol": OtherSymbol,
    }
    try:
        value = eval(code, ns)
        return repr(value)
    except (ValueError, TypeError, AttributeError) as exc:
        return type(exc).__name__, str(exc)


CASES = [
    "type(a) is CustomSymbol",
    "a.func is CustomSymbol",
    "a.shape",
    "a.name",
    "a.args[0].name",
    "a.free_symbols == {a}",
    "a.is_number",
    "a.is_commutative",
    "a.kind",
    "str(a)",
    "m.srepr(a)",
    "m.latex(a)",
    "m.pretty(a, use_unicode=False)",
    "a[0,1]",
    "a.T",
    "a.T.shape",
    "a + b",
    "a * b",
    "a + a",
    "(a * b).shape",
    "a != m.MatrixSymbol('X', 2, 2)",
    "a != OtherSymbol('X', 2, 2)",
    "a == CustomSymbol('X', 2, 2)",
    "hash(a) == hash(CustomSymbol('X', 2, 2))",
    "a.func(*a.args) == a",
    "type(a.func(*a.args)) is CustomSymbol",
    "a.as_explicit()",
    "m.Matrix([a])",
    "m.Matrix([[a]])",
    "m.ImmutableMatrix([a])",
    "m.Matrix([a, a])",
    "CustomSymbol('Z', n, n).free_symbols == {CustomSymbol('Z', n, n)}",
    "CustomSymbol('Z', n, n).subs(n, 3).shape",
    "type(CustomSymbol('Z', n, n).subs(n, 3)) is CustomSymbol",
    "a.subs(a, b) == b",
    "m.diff(a, n)",
    "m.diff(a[0,1], n)",
    "CustomSymbol('X', -1, 2)",
    "CustomSymbol('X', 1.5, 2)",
]


@pytest.mark.parametrize("code", CASES)
def test_inherited_symbol_class_and_matrix_semantics(code):
    assert observe(sympy_bela, code) == observe(sympy, code)


def test_explicit_overrides_survive_container_and_native_operations():
    class NativeSymbol(sympy_bela.MatrixSymbol):
        def as_explicit(self):
            return sympy_bela.ImmutableMatrix([[1, 2], [3, 4]])

    a = NativeSymbol("X", 2, 2)
    assert type(a) is NativeSymbol
    assert sympy_bela.Matrix([a]) == sympy_bela.Matrix([[1, 2], [3, 4]])
    assert (a * a).shape == (2, 2)
    assert a.free_symbols == {a}


def test_equal_fresh_instances_keep_their_own_state_in_containers():
    class Tagged(sympy_bela.MatrixSymbol):
        pass

    a = Tagged("X", 2, 2)
    b = Tagged("X", 2, 2)
    a.tag, b.tag = 1, 2
    assert a == b and a is not b
    assert sympy_bela.Tuple(a)[0] is a
    assert sympy_bela.Tuple(b)[0] is b
    assert sympy_bela.Tuple(a)[0].tag == 1
    assert sympy_bela.Tuple(b)[0].tag == 2


def test_explicit_symbol_and_printing_overrides_take_precedence():
    class Custom(sympy_bela.MatrixSymbol):
        def _sympystr(self, printer):
            return "custom text"

        def _latex(self, printer):
            return "custom latex"

        @property
        def free_symbols(self):
            return {sympy_bela.Symbol("special")}

    a = Custom("X", 2, 2)
    assert str(a) == "custom text"
    assert sympy_bela.latex(a) == "custom latex"
    assert a.free_symbols == {sympy_bela.Symbol("special")}
