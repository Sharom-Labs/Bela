"""Public functional AGCA shapes: streaming, identity and owned parent data."""

import importlib
import inspect

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_basis_elements_keep_their_original_parent(library):
    lib = import_compat(library)
    x = lib.Symbol("x")
    free = lib.QQ.old_poly_ring(x).free_module(2)
    basis = free.basis()
    assert isinstance(basis, tuple)
    assert all(e.module is free for e in basis)
    assert str(basis) == "([1, 0], [0, 1])"


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_abstract_reduction_retains_argument_identity(library):
    lib = import_compat(library)
    x = lib.Symbol("x")
    ring = lib.QQ.old_poly_ring(x)
    sub = ring.free_module(1).submodule([x])
    value = object()
    modules = importlib.import_module(library + ".polys.agca.modules")
    ideals = importlib.import_module(library + ".polys.agca.ideals")
    assert modules.SubModule.reduce_element(sub, value) is value
    assert ideals.Ideal.reduce_element(ring.ideal(x), value) is value


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_reduction_accepts_a_one_pass_vector(library):
    lib = import_compat(library)
    x = lib.Symbol("x")
    ring = lib.QQ.old_poly_ring(x)
    free = ring.free_module(2)
    sub = free.submodule([x, 0], [0, x])
    assert (
        str(sub.reduce_element(iter([ring.convert(x + 1), ring.convert(0)])))
        == "[1, 0]"
    )


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_free_module_keeps_its_abstract_submodule_interface(library):
    lib = import_compat(library)
    modules = importlib.import_module(library + ".polys.agca.modules")
    # This retained PyO3 abstract interface has a positional-only receiver;
    # only its concrete implementations have migrated to shared descriptors.
    signature = inspect.signature(modules.FreeModule.submodule)
    assert tuple(signature.parameters) == ("self", "gens")
    assert signature.parameters["gens"].kind is inspect.Parameter.VAR_POSITIONAL
    abstract = modules.FreeModule(lib.QQ, 1)
    concrete = lib.QQ.old_poly_ring(lib.Symbol("x")).free_module(1)
    for receiver in (abstract, concrete):
        for args in ((), ([1],)):
            with pytest.raises(NotImplementedError) as error:
                modules.FreeModule.submodule(receiver, *args)
            assert error.value.args == ()
    assert str(concrete.submodule([1])) == "<[1]>"
