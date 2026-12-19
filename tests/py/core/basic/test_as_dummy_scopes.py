"""``as_dummy`` alpha-renaming preserves lexical scope and free symbols
(SymPy master #30781), also for user binders and ``Basic.as_dummy``."""

import pytest
import sympy_bela.sympy as S


def test_nested_canonical_scopes():
    u, v, x, y, a, b = S.symbols("u v x y _0 _1")
    expected = S.Lambda(a, S.Lambda(b, a + b))
    assert S.Lambda(y, S.Lambda(x, x + y)).as_dummy() == expected
    assert S.Lambda(v, S.Lambda(u, u + v)).as_dummy() == expected
    assert S.Lambda(x, S.Lambda(x, x + y)).as_dummy() == S.Lambda(a, S.Lambda(b, b + y))
    assert expected.as_dummy() == expected


def test_sibling_scopes_and_collection():
    u, v, x, y, a, b = S.symbols("u v x y _0 _1")
    expected = S.Basic(S.Lambda(a, a + 1), S.Lambda(a, a + 2))
    assert S.Basic(S.Lambda(x, x + 1), S.Lambda(y, y + 2)).as_dummy() == expected
    assert S.Basic(S.Lambda(v, v + 1), S.Lambda(u, u + 2)).as_dummy() == expected
    first = S.Lambda(x, S.Lambda(y, x + y))
    second = S.Lambda(y, S.Lambda(x, x + y))
    assert (first + second).as_dummy() == 2 * S.Lambda(a, S.Lambda(b, a + b))


def test_shared_subexpression_has_occurrence_scopes():
    x, y, a, b = S.symbols("x y _0 _1")
    inner = S.Lambda(x, x + 1)
    assert S.Basic(inner, S.Lambda(y, inner)).as_dummy() == S.Basic(
        S.Lambda(a, a + 1), S.Lambda(a, S.Lambda(b, b + 1))
    )


def test_free_canonical_names_remain_free():
    x, y, a, b, c = S.symbols("x y _0 _1 _2")
    original = S.Lambda(x, S.Lambda(y, x + y + a))
    assert original.as_dummy() == S.Lambda(b, S.Lambda(c, a + b + c))
    assert original.as_dummy().free_symbols == {a}


def test_identity_function_has_an_ordinary_bound_symbol():
    x, y = S.symbols("x y")
    assert S.Lambda(x, x) is S.Lambda(y, y) is S.S.IdentityFunction
    assert S.Lambda(x, x).bound_symbols == (x,)


def test_host_binding_metadata_uses_engine_scopes():
    class Binder(S.Basic):
        @property
        def bound_symbols(self):
            return (self.args[0],)

        @property
        def free_symbols(self):
            return self.args[1].free_symbols - set(self.bound_symbols)

    x, y, a, b = S.symbols("x y _0 _1")
    assert Binder(y, Binder(x, x + y)).as_dummy() == Binder(a, Binder(b, a + b))


def test_base_method_does_not_use_symbol_override():
    x = S.Symbol("x", positive=True)
    assert S.Basic.as_dummy(x) == x
    assert S.Basic.as_dummy(S.sin(x)) == S.sin(x)
    dummy = x.as_dummy()
    assert dummy.is_Dummy and dummy.name == "x" and dummy.is_positive is None
    assert x.as_dummy() != dummy
    assert S.Symbol("n", commutative=False).as_dummy().is_commutative is False


def test_optional_host_binding_metadata_and_errors():
    class Absent(S.Basic):
        @property
        def bound_symbols(self):
            raise AttributeError("no binding protocol")

    class Broken(S.Basic):
        @property
        def bound_symbols(self):
            raise ValueError("broken binding protocol")

    class Invalid(S.Basic):
        bound_symbols = None

    x = S.Symbol("x")
    assert Absent(x).as_dummy() == Absent(x)
    with pytest.raises(ValueError, match="broken binding protocol"):
        Broken(x).as_dummy()
    with pytest.raises(TypeError, match="not iterable"):
        Invalid(x).as_dummy()
