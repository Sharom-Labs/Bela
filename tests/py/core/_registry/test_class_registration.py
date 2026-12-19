"""Class assumption discovery must respect MRO shadowing and dynamic metaclasses."""

import sympy
import sympy_bela.sympy as sympy_bela


def _shadowing_facts(m):
    class Base(m.Expr):
        is_positive = True

    class Derived(Base):
        is_positive = property(lambda self: None)

    x = m.Symbol("x")
    return [
        (cls.__name__, fact, getattr(cls(x), fact))
        for cls in (Base, Derived)
        for fact in ("is_positive", "is_real", "is_extended_positive")
    ]


def test_property_over_inherited_boolean_as_sympy():
    # SymPy replaces a property over a fact the bases decide by the
    # deduced value.
    assert _shadowing_facts(sympy_bela) == _shadowing_facts(sympy)


def _dynamic_metaclass_lookups(m):
    looked_up = []

    class DynamicMeta(type):
        def __getattr__(cls, name):
            if name.startswith("is_"):
                looked_up.append(name)
            raise AttributeError(name)

    class Custom(m.Expr, metaclass=DynamicMeta):
        pass

    x = Custom()
    return looked_up, x.is_positive, x.is_commutative


def test_dynamic_metaclass_fact_lookups_as_sympy():
    # Every fact has a class attribute (Basic's property at least), so a
    # metaclass __getattr__ is never asked for one.
    assert _dynamic_metaclass_lookups(sympy_bela) == _dynamic_metaclass_lookups(sympy)


def test_descriptor_added_hook_is_visible_through_live_dictionary_views():
    class AddHook:
        def __get__(self, instance, owner):
            owner._eval_is_positive = lambda self: True

    class Custom(sympy_bela.Expr):
        is_positive = AddHook()

    value = Custom(sympy_bela.Symbol("x"))
    # The descriptor itself returns None; the inferred fact needs the
    # newly added native hook to have been discovered during registration.
    assert value.is_real is True
    assert value.is_extended_positive is True


def test_descriptor_changing_bases_uses_the_new_mro_for_hook_discovery():
    class Original(sympy_bela.Expr):
        pass

    class Replacement(sympy_bela.Expr):
        def _eval_is_positive(self):
            return True

    class ChangeBases:
        def __get__(self, instance, owner):
            owner.__bases__ = (Replacement,)

    class Custom(Original):
        is_positive = ChangeBases()

    value = Custom(sympy_bela.Symbol("x"))
    assert Custom.__bases__ == (Replacement,)
    assert value.is_real is True
    assert value.is_extended_positive is True
