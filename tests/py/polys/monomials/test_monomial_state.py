"""Owned monomial slots, aliases and retained caller constructors."""

import gc
import importlib
import pickle
import weakref

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "with_gens,protocol",
    [(False, p) for p in range(pickle.HIGHEST_PROTOCOL + 1)]
    + [(True, p) for p in range(2, pickle.HIGHEST_PROTOCOL + 1)],
)
def test_pickle_compares_all_visible_attributes_and_hides_engine_handle(
    with_gens, protocol
):
    from sympy_bela.sympy.polys.monomials import Monomial

    gens = sympy_bela.symbols("x y z") if with_gens else None
    original = Monomial((1, 2, 3), gens)
    restored = pickle.loads(pickle.dumps(original, protocol=protocol))
    assert type(restored) is Monomial
    assert restored.exponents == (1, 2, 3)
    assert restored.gens == gens
    for name in dir(original):
        value = getattr(original, name)
        if not callable(value):
            assert getattr(restored, name) == value, name
    assert original == restored
    restored.exponents = (4, 5, 6)
    assert original != restored


@pytest.mark.parametrize("lib", [sympy_bela, sympy], ids=lambda lib: lib.__name__)
def test_quotient_exception_keeps_operands(lib):
    cls = importlib.import_module(f"{lib.__name__}.polys.monomials").Monomial
    error = importlib.import_module(
        f"{lib.__name__}.polys.polyerrors"
    ).ExactQuotientFailed
    value = cls((1,))
    with pytest.raises(error) as raised:
        value / (2,)
    assert raised.value.f is value
    assert raised.value.g.exponents == (2,)


@pytest.mark.parametrize("lib", [sympy_bela, sympy])
def test_subclass_constructor_and_rebuild_hooks(lib):
    M = importlib.import_module(lib.__name__ + ".polys.monomials").Monomial

    class Child(M):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, **kwargs)
            self.tag = 123

    x = lib.Symbol("x")
    m = Child((3,), (x,))
    result = m.gcd((2,))
    assert type(result) is Child and result.tag == 123

    class Hook(M):
        def rebuild(self, exponents, gens=None):
            return ("hook", exponents, gens)

    hook = Hook((3,))
    assert hook.gcd((2,)) == ("hook", (2,), None)


def test_cycles_and_rebuild_callbacks_are_collected():
    from sympy_bela.sympy.polys.monomials import Monomial

    class Hook(Monomial):
        def rebuild(self, exponents, gens=None):
            return type(self)(exponents, gens)

    enabled = gc.isenabled()
    gc.disable()
    try:
        gens = []
        m = Hook((1,), gens)
        gens.append(m)
        ref = weakref.ref(m)
        del m, gens
        # The new cycle is still in generation zero.
        gc.collect(0)
        assert ref() is None
    finally:
        if enabled:
            gc.enable()
