"""Shared ideal predicates, representations and independent ring metadata."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def ideal_class(library):
    return importlib.import_module(
        f"{library.__name__}.polys.agca.ideals"
    ).ModuleImplementedIdeal


@pytest.mark.parametrize("order", ["grevlex", "ilex"])
@pytest.mark.parametrize("ground", ["QQ", "GF(5)", "QQ<sqrt(2)>"])
def test_declared_ring_is_not_the_module_ring(order, ground):
    def run(library):
        x, y = library.symbols("x y")
        domain = importlib.import_module(
            f"{library.__name__}.polys.polyoptions"
        ).Domain.preprocess(ground)
        r = domain.old_poly_ring(x, order=order)
        s = domain.old_poly_ring(y, order=order)
        ideal = ideal_class(library)(r, s.free_module(1).submodule([y + 1]))
        result = (repr(ideal), str(ideal), str(ideal.ring), str(ideal._module.ring))
        result += (str(r.quotient_ring(ideal)),)
        return result

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("method", ["__repr__", "is_whole_ring"])
def test_invalid_unbound_receiver(method):
    def run(library):
        try:
            getattr(ideal_class(library), method)(1)
        except Exception as error:  # noqa: BLE001 - exact source exception
            return type(error).__name__, str(error)
        pytest.fail("invalid receiver unexpectedly accepted")

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("rank", [0, 2, 3])
def test_malformed_ideal_generator_unpacking_is_a_source_error(rank):
    def run(library):
        x = library.Symbol("x")
        ring = library.QQ.old_poly_ring(x)
        module = ring.free_module(rank).submodule([1] * rank)
        ideal = ideal_class(library)(ring, module)
        try:
            repr(ideal)
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error)
        pytest.fail("expected unpack error")

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("rank", [0, 1, 3])
@pytest.mark.parametrize("order", ["grevlex", "ilex"])
@pytest.mark.parametrize("ground", ["QQ", "GF(5)", "QQ<sqrt(2)>"])
def test_zero_arbitrary_module_rank(rank, order, ground):
    def run(library):
        x = library.Symbol("x")
        domain = library.GF(5) if ground == "GF(5)" else library.QQ
        if ground == "QQ<sqrt(2)>":
            domain = domain.algebraic_field(library.sqrt(2))
        ring = domain.old_poly_ring(x, order=order)
        free = ring.free_module(rank)
        zero = [0] * rank
        nonzero = [x] * rank
        result = []
        for gens in [(), (zero,), (nonzero,), (zero, nonzero)]:
            ideal = ideal_class(library)(ring, free.submodule(*gens))
            value = ideal.is_zero()
            assert type(value) is bool
            result.append(value)
        return result

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("library", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_copy_and_pickle_use_plain_state(library):
    # Isolate Ideal's own storage from the old-domain/module codecs: the
    # constructor accepts arbitrary module objects without coercion.
    cls = ideal_class(library)
    ideal = cls(library.QQ, {"values": [1, 2]})
    shallow = copy.copy(ideal)
    assert shallow is not ideal
    assert shallow._module == ideal._module
    assert shallow.ring == ideal.ring
    deep = copy.deepcopy(ideal)
    assert deep._module == ideal._module
    for protocol in range(pickle.HIGHEST_PROTOCOL + 1):
        rebuilt = pickle.loads(pickle.dumps(ideal, protocol))
        assert type(rebuilt) is cls
        assert rebuilt.ring == library.QQ
        assert rebuilt._module == ideal._module


@pytest.mark.parametrize("library", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_cosets_construct_from_base_ring_elements(library):
    x = library.Symbol("x")
    ring = library.QQ.old_poly_ring(x)
    ideal = ring.ideal(x**2 + 1)
    quotient = ring / ideal
    element = ring.convert(x) ** 2
    assert quotient.to_sympy(quotient.new(element)) == -1
    assert quotient.to_sympy(quotient(element)) == -1
    assert -1 + ideal == element + ideal
