"""Parent state: copy/pickle protocols, ownership, domain-parent lifetime and
subclassing of the ring, field and Puiseux families."""

import copy
import gc
import importlib
import pickle
import weakref

import pytest
import sympy
import sympy.polys.rings
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.rings as _bela_sympy_polys_rings  # noqa: F401 - load the submodule
from compat_imports import import_compat


def parent(lib, field=False):
    if field:
        module = __import__(lib.__name__ + ".polys.fields", fromlist=["field"])
        return module.field("x", lib.ZZ)
    module = __import__(lib.__name__ + ".polys.rings", fromlist=["ring"])
    return module.ring("x", lib.ZZ)


def protocols(lib, field):
    ring, _ = parent(lib, field)
    ring.tag = [7]
    results = []
    for operation in (
        copy.copy,
        copy.deepcopy,
        lambda r: pickle.loads(pickle.dumps(r)),
    ):
        try:
            result = operation(ring)
        except RuntimeError as error:
            results.append((type(error).__name__, str(error)))
        else:
            results.append(
                (
                    result == ring,
                    result.gens == ring.gens,
                    result.tag == ring.tag,
                    result.ring == ring.ring,
                )
            )
    return results


@pytest.mark.parametrize("field", [False, True])
def test_source_copy_deepcopy_pickle(field):
    assert protocols(sympy_bela, field) == protocols(sympy, field)


def test_zero_one_and_constructor_aliases_match_source():
    for lib in (sympy_bela, sympy):
        ring, x = parent(lib)
        zero = ring.zero
        zero[(0,)] = 7
        assert zero[(0,)] == 7
        assert not ring.zero
        independent = x.copy()
        x[(0,)] = 9
        assert (0,) not in independent


@pytest.mark.parametrize("lib", [sympy_bela, sympy])
def test_parent_method_result_graph(lib):
    ring, x = parent(lib)
    domain = ring.to_domain()
    assert domain.ring is ring
    field = ring.to_field()
    assert field.ring is not ring and field.ring == ring
    assert field.to_domain().field is field
    assert field.to_ring() is not field.ring
    assert field.to_ring() == ring
    assert ring.is_element(x)
    assert ring.monomial_basis(-1) == (1,)
    assert ring.ground_new(3).ring is ring
    assert ring.symmetric_poly(1).ring is ring


@pytest.mark.parametrize("lib", [sympy_bela, sympy])
def test_empty_parent_dense_input(lib):
    module = __import__(lib.__name__ + ".polys.rings", fromlist=["ring"])
    (ring,) = module.ring("", lib.ZZ)
    assert not ring.from_list([])
    assert not ring.from_list([[], []])
    with pytest.raises(TypeError, match="object of type 'int' has no len"):
        ring.from_list([1])


@pytest.mark.parametrize("lib", [sympy_bela, sympy])
def test_fraction_child_aliases_and_copy(lib):
    field, x = parent(lib, True)
    independent = x.copy()
    x.numer[(0,)] = 3
    assert (0,) not in independent.numer
    copied = copy.copy(field)
    assert copied.zero == field.zero
    assert copied.one == field.one


@pytest.fixture
def young_parent():
    """Keep the newly constructed parent in generation zero until probed."""
    enabled = gc.isenabled()
    gc.disable()
    try:
        yield
    finally:
        if enabled:
            gc.enable()


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("field", [False, True])
def test_domain_retains_its_exact_parent_without_a_permanent_registry_root(
    backend, field, young_parent
):
    api = import_compat(backend)
    parent, generator = (api.field if field else api.ring)(
        "domain_parent_lifetime_x", api.QQ
    )
    domain = parent.to_domain()
    attribute = "field" if field else "ring"
    assert getattr(domain, attribute) is parent
    reference = weakref.ref(parent)
    del parent, generator
    gc.collect(0)
    assert reference() is not None
    assert getattr(domain, attribute) is reference()
    del domain
    gc.collect()
    assert reference() is None


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("field", [False, True])
def test_multiple_domain_wrappers_do_not_hide_a_parent_cycle(backend, field):
    api = import_compat(backend)
    # Keep the new cycle in generation zero through the collection. A full
    # collection here scans the unrelated heap accumulated by the gate worker.
    enabled = gc.isenabled()
    gc.disable()
    try:
        parent, generator = (api.field if field else api.ring)("domain_cycle_x", api.QQ)
        first, second = parent.to_domain(), parent.to_domain()
        assert first is not second
        parent.domain_cycle = (first, second)
        reference = weakref.ref(parent)
        del parent, generator, first, second
        gc.collect(0)
        assert reference() is None
    finally:
        if enabled:
            gc.enable()


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("field", [False, True])
def test_a_live_second_domain_keeps_the_shared_parent_cycle_alive(
    backend, field, young_parent
):
    api = import_compat(backend)
    parent, generator = (api.field if field else api.ring)(
        "domain_live_alias_x", api.QQ
    )
    first, second = parent.to_domain(), parent.to_domain()
    parent.domain_cycle = first
    reference = weakref.ref(parent)
    del parent, generator, first
    gc.collect(0)
    assert reference() is not None
    assert getattr(second, "field" if field else "ring") is reference()
    del second
    gc.collect()
    assert reference() is None


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
@pytest.mark.parametrize("field", [False, True])
def test_direct_compound_domain_constructor_retains_source_parent(backend, field):
    api = import_compat(backend)
    parent, _ = (api.field if field else api.ring)("direct_domain_parent_x", api.QQ)
    cls = api.FractionField if field else api.PolynomialRing
    name = "domain_or_field" if field else "domain_or_ring"
    for domain in (
        cls(parent),
        cls(**{name: parent}),
        cls(parent, symbols=None, order=None),
    ):
        assert getattr(domain, "field" if field else "ring") is parent


KINDS = (
    "PolyRing",
    "PolyElement",
    "FracField",
    "FracElement",
    "PuiseuxRing",
    "PuiseuxPoly",
)


def make(lib, kind, cls=None):
    rings = importlib.import_module(lib.__name__ + ".polys.rings")
    fields = importlib.import_module(lib.__name__ + ".polys.fields")
    puiseux = importlib.import_module(lib.__name__ + ".polys.puiseux")
    if kind in ("PolyRing", "FracField", "PuiseuxRing"):
        module = {"PolyRing": rings, "FracField": fields, "PuiseuxRing": puiseux}[kind]
        return (cls or getattr(module, kind))("x", lib.QQ)
    if kind == "PolyElement":
        ring, _ = rings.ring("x", lib.QQ)
        return (cls or rings.PolyElement)(ring, {(1,): lib.QQ.one})
    if kind == "FracElement":
        field, x = fields.field("x", lib.QQ)
        return (cls or fields.FracElement)(field, x.numer, x.denom)
    ring = puiseux.PuiseuxRing("x", lib.QQ)
    return (cls or puiseux.PuiseuxPoly)(ring.poly_ring.gens[0], ring)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("kind", KINDS)
def test_subclass_construction_and_override(lib, kind):
    base = type(make(lib, kind))

    class Child(base):
        @property
        def marker(self):
            return "subclass property"

        def __str__(self):
            return "subclass string"

    value = make(lib, kind, Child)
    assert type(value) is Child
    assert value.marker == "subclass property"
    assert str(value) == "subclass string"


def outcome(lib, kind, operation):
    value = make(lib, kind)
    try:
        result = operation(value)
    except Exception as error:  # noqa: BLE001 - compare observable reference errors
        return type(error).__name__, str(error)
    return ("ok", type(result).__name__, str(result), result == value)


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize(
    "operation", [copy.copy, copy.deepcopy], ids=["copy", "deepcopy"]
)
def test_copy_protocol_matches_live_reference(kind, operation):
    assert outcome(sympy_bela, kind, operation) == outcome(sympy, kind, operation)


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("protocol", range(6))
def test_pickle_protocol_matches_live_reference(kind, protocol):
    def operation(value):
        return pickle.loads(pickle.dumps(value, protocol=protocol))

    assert outcome(sympy_bela, kind, operation) == outcome(sympy, kind, operation)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=["sympy", "sympy_bela"])
def test_assembled_generator_hashes_match_fresh_elements(lib):
    for count in (1, 2, 3, 7):
        parent = lib.polys.rings.PolyRing(
            lib.symbols(f"assembly_hash_0:{count}"), lib.ZZ
        )
        for generator in parent.gens:
            fresh = parent.dtype(dict(generator))
            assert fresh == generator
            assert hash(fresh) == hash(generator)
            assert len({fresh, generator}) == 1
