"""Source generator tuples remain the parent's actual language objects."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("module", [sympy, sympy_bela])
@pytest.mark.parametrize("field", [False, True])
@pytest.mark.parametrize("kind", ["list", "tuple_subclass"])
def test_constructor_converts_other_expression_sequences(module, field, kind):
    from importlib import import_module

    class Symbols(tuple):
        pass

    elements = (module.Symbol("converted_tuple_x"), module.Symbol("converted_tuple_y"))
    supplied = list(elements) if kind == "list" else Symbols(elements)
    namespace = import_module(
        f"{module.__name__}.polys.{'fields' if field else 'rings'}"
    )
    cls = namespace.FracField if field else namespace.PolyRing
    parent = cls(supplied, module.ZZ)
    assert type(parent.symbols) is tuple
    assert parent.symbols == tuple(elements)
