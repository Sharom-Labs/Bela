"""State/aliasing requirements for the pending general numberfield classes.

The same scenarios run against live SymPy and bela; C fixtures live beside
these tests in tests/corpora/native_cases/polys/nf_*9.py.
"""

import gc
import importlib
import pickle
import weakref

import pytest
from compat_imports import import_compat


@pytest.fixture(params=["sympy", "sympy_bela"])
def library(request):
    return import_compat(request.param)


def package(library, name):
    return importlib.import_module(f"{library.__name__}.polys.{name}")


def basis(library):
    x = library.Symbol("x")
    cls = package(library, "numberfields.modules").PowerBasis
    return cls(library.Poly(x**2 - 2, x))


def test_element_retains_column_and_reads_live_denominator(library):
    mod = package(library, "numberfields.modules")
    a = basis(library)
    e = mod.ModuleElement(a, mod.to_col([2, 4]), denom=4)
    assert e.coeffs == [2, 4]
    assert str(e.QQ_col) == "DomainMatrix([[1/2], [1]], (2, 1), QQ)"
    assert e.reduced().coeffs == [1, 2]
    assert e.reduced().denom == 2


def test_submodule_tables_and_parent_identity(library):
    mod = package(library, "numberfields.modules")
    a = basis(library)
    matrix = mod.to_col([1, 0]).hstack(mod.to_col([0, 1]))
    table = {0: {0: [1, 0], 1: [0, 1]}, 1: {1: [2, 0]}}
    b = mod.Submodule(a, matrix, mult_tab=table)
    assert b.parent is a
    assert b.matrix == matrix
    assert b.mult_tab() == table
    assert b.ancestors(include_self=True) == [a, b]
    assert b.basis_element_pullbacks()[1].module is a
    trimmed = b.discard_before(1)
    assert trimmed.parent is a
    assert trimmed.mult_tab() == {0: {0: [0]}}


def test_reduction_reads_live_basis_pullbacks(library):
    mod = package(library, "numberfields.modules")
    a = basis(library)
    b = a.submodule_from_gens([5 * a(0), 3 * a(1)])
    elt = a(mod.to_col([9, 8]))
    assert b.reduce_element(elt).coeffs == [4, 2]


def test_homomorphism_preserves_arbitrary_mapping(library):
    mod = package(library, "numberfields.modules")
    a = basis(library)
    hom = mod.ModuleHomomorphism(a, a, lambda e: e * 2)
    assert hom.matrix().to_list() == [[2, 0], [0, 2]]


def test_inner_endomorphism_live_closure(library):
    mod = package(library, "numberfields.modules")
    a = basis(library)
    hom = mod.InnerEndomorphism(a, a(1))
    assert hom.matrix().to_list() == [[0, 2], [1, 0]]


def test_find_min_poly_mutates_supplied_powers(library):
    mod = package(library, "numberfields.modules")
    a = basis(library)
    alpha = a(1)
    powers = []
    x = library.Symbol("x")
    polynomial = mod.find_min_poly(alpha, library.QQ, x=x, powers=powers)
    assert polynomial == library.Poly(x**2 - 2, x, domain=library.QQ)
    assert len(powers) == 3
    assert powers[1] is alpha
    assert all(e.module is a for e in powers)


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_numberfield_plain_state_pickling(library, protocol):
    a = basis(library)
    a.mult_tab()
    e = a(1, denom=3)
    e.extra = [a, e.col]
    if protocol < 2:
        with pytest.raises(
            NotImplementedError, match="Only pickle protocol 2 or higher"
        ):
            pickle.dumps(e, protocol=protocol)
        return
    result = pickle.loads(pickle.dumps(e, protocol=protocol))
    assert result == e
    assert result.extra[0] is result.module
    assert result.extra[1] is result.col
    assert result.module._mult_tab == a._mult_tab


def endomorphism_snapshot(lib):
    r = import_compat(lib)
    m = importlib.import_module(lib + ".polys.numberfields.modules")
    p = m.PowerBasis(r.Poly(r.cyclotomic_poly(5)))
    ring = p.endomorphism_ring()
    f = ring.inner_endomorphism(p(1))
    out = [type(ring).__name__, type(f).__name__]
    out.extend(
        str(x)
        for x in (f.matrix(), f.matrix(3), f.kernel(), f.kernel(3), ring.represent(f))
    )
    out.append(str(f.mapping(p(2))))
    g = m.ModuleEndomorphism(p, lambda x: 2 * x)
    out.extend([str(g.matrix()), str(g.kernel()), str(g.matrix(5))])
    return out


def test_endomorphism_ring_matches_sympy():
    assert endomorphism_snapshot("sympy_bela") == endomorphism_snapshot("sympy")


def test_module_homomorphism_cycles_are_collected(library):
    m = package(library, "numberfields.modules")
    enabled = gc.isenabled()
    gc.disable()
    try:
        obj = m.ModuleHomomorphism(None, None, None)
        obj.domain = obj
        ref = weakref.ref(obj)
        del obj
        # The newly allocated cycle has not moved out of generation zero.
        gc.collect(0)
        assert ref() is None
    finally:
        if enabled:
            gc.enable()


def algebraic_number_values(lib):
    s = import_compat(lib)
    cls = s.AlgebraicNumber
    a = cls(s.sqrt(2), [3, 2], alias="t")
    out = [
        str(a),
        str(a.as_expr()),
        str(a.as_poly()),
        a.is_aliased,
        a.is_primitive_element,
    ]
    out += [
        str(a.coeffs()),
        str(a.native_coeffs()),
        str(a.primitive_element()),
        str(a.field_element([5, 4])),
    ]
    out.append(str(a.minpoly_of_element()))
    out += [str(a.to_root()), str(a.to_primitive_element()), a.free_symbols == set()]
    # Basic's pickle reconstructs from args, rather than copying mutable fields.
    for protocol in range(6):
        try:
            b = pickle.loads(pickle.dumps(a, protocol))
        except (
            AttributeError,
            TypeError,
            ValueError,
            NotImplementedError,
            pickle.PickleError,
        ) as exc:
            out.append((type(exc).__name__, str(exc)))
        else:
            out += [str(b), str(b.rep), b.alias == s.Symbol("t")]
    return out


def test_algebraic_number_values_and_pickle_match_sympy():
    assert algebraic_number_values("sympy_bela") == algebraic_number_values("sympy")
